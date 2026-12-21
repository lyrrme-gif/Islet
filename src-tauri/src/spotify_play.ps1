# Play the top Spotify result by pressing the app's own Play button (Windows accessibility). No Premium or key needed.
# NOTE: no double quote characters in this file, so it can be passed to powershell as one argument.
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes                                   # Windows accessibility library
Start-Process ('spotify:search:' + $env:ISLET_QUERY)                                           # open the search (words already encoded)
$auto = [Windows.Automation.AutomationElement]                                                 # short name
$only = New-Object Windows.Automation.PropertyCondition($auto::ControlTypeProperty, [Windows.Automation.ControlType]::Button)  # buttons only
$end = (Get-Date).AddSeconds(15)                                                               # give up after this
Start-Sleep -Milliseconds 2500                                                                 # let the new results replace the old page
while ((Get-Date) -lt $end) {                                                                  # keep looking until the results are there
    $app = Get-Process Spotify -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1  # the window
    if ($app) {                                                                                # the app is open
        $all = @($auto::FromHandle($app.MainWindowHandle).FindAll('Descendants', $only))       # every button in it
        $bar = $all | Where-Object { $_.Current.Name -eq 'Previous' } | Select-Object -First 1 # marks the bottom player bar
        $limit = if ($bar) { $bar.Current.BoundingRectangle.Y - 40 } else { 100000 }           # results are above the bar
        $hit = $all | Where-Object { $_.Current.Name -match '^Play( |$)' -and $_.Current.BoundingRectangle.Y -lt $limit } |  # result Play buttons
            Sort-Object { $_.Current.BoundingRectangle.Y } | Select-Object -First 1            # the highest one = top result
        if ($hit) {                                                                            # found it
            $hit.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()       # press it without moving the mouse
            Start-Sleep -Milliseconds 1500                                                     # let the song start
            $title = (Get-Process -Id $app.Id).MainWindowTitle                                 # while playing the title is Artist - Song
            if ($title -match ' - ') { 'Playing ' + $title + ' on Spotify.'; exit 0 }          # confirmed
            'Pressed play in Spotify.'; exit 0                                                 # pressed but not confirmed
        }
    }
    Start-Sleep -Milliseconds 500                                                              # try again shortly
}
'Spotify showed no Play button.'; exit 1                                                       # nothing found
