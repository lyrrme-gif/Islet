# Play in Spotify: first the song's direct link, else press the app's own Play button (Windows accessibility). No Premium or key needed.
# NOTE: no double quote characters in this file, so it can be passed to powershell as one argument.
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes                                   # Windows accessibility library
[Console]::OutputEncoding = [Text.Encoding]::UTF8                                              # keep accents in song names
if ($env:ISLET_TRACK) {                                                                        # the song's id was found
    $wait = if (Get-Process Spotify -ErrorAction SilentlyContinue) { 4 } else { 10 }           # a closed app needs longer
    $app = Get-Process Spotify -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1  # Spotify's window
    if ($app -and $app.MainWindowTitle.Contains(' - ')) {                                      # a song is playing: the link would be ignored
        $send = Add-Type -Name Keys -Namespace Islet -PassThru -MemberDefinition ('[DllImport({0}user32.dll{0})] public static extern IntPtr SendMessage(IntPtr w, int m, IntPtr a, IntPtr b);' -f [char]34)  # Windows messages
        [void]$send::SendMessage($app.MainWindowHandle, 0x319, [IntPtr]::Zero, [IntPtr](47 -shl 16))  # tell Spotify alone to pause
        Start-Sleep -Milliseconds 700                                                          # let it stop
    }
    Start-Process ('spotify:track:' + $env:ISLET_TRACK + ':play')                              # unofficial link: opens and starts the song
    $stop = (Get-Date).AddSeconds($wait)                                                       # stop waiting after this
    while ((Get-Date) -lt $stop) {                                                             # watch the window title
        Start-Sleep -Milliseconds 500                                                          # look twice a second
        $title = Get-Process Spotify -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1 -ExpandProperty MainWindowTitle  # Artist - Song while playing
        $at = if ($title) { $title.IndexOf(' - ') } else { -1 }                                # where the song name starts
        if ($at -ge 0 -and $title.Substring($at).ToLower().Contains($env:ISLET_SONG.ToLower())) { 'Playing ' + $title + ' on Spotify.'; exit 0 }  # the right song runs
    }
}                                                                                              # no id or nothing started: use the button
Start-Process ('spotify:search:' + $env:ISLET_QUERY)                                           # open the search (words already encoded)
$auto = [Windows.Automation.AutomationElement]                                                 # short name
$only = New-Object Windows.Automation.PropertyCondition($auto::ControlTypeProperty, [Windows.Automation.ControlType]::Button)  # buttons only
$skip = 'by', 'playlist', 'song'                                                               # glue words, not part of a name
function Split-Words($text) { @([regex]::Split($text.ToLower(), '[^\p{L}\p{Nd}]+') | Where-Object { $_ -and $skip -notcontains $_ }) }  # text to small words
$asked = Split-Words $env:ISLET_WORDS                                                          # what the user asked for
$end = (Get-Date).AddSeconds(15)                                                               # give up after this
Start-Sleep -Milliseconds 2500                                                                 # let the new results replace the old page
while ((Get-Date) -lt $end) {                                                                  # keep looking until the results are there
    $app = Get-Process Spotify -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1  # the window
    if ($app) {                                                                                # the app is open
        $all = @($auto::FromHandle($app.MainWindowHandle).FindAll('Descendants', $only))       # every button in it
        $bar = $all | Where-Object { $_.Current.Name -eq 'Previous' } | Select-Object -First 1 # marks the bottom player bar
        $limit = if ($bar) { $bar.Current.BoundingRectangle.Y - 40 } else { 100000 }           # results are above the bar
        $plays = @($all | Where-Object { $_.Current.Name -match '^Play ' -and $_.Current.BoundingRectangle.Y -lt $limit } |  # Play buttons with a name
            Sort-Object { $_.Current.BoundingRectangle.Y })                                    # highest first
        # ONLY a button named like the request may be pressed (another one would start a wrong song). First: every word of its name was asked.
        $hit = $plays | Where-Object { $n = Split-Words ($_.Current.Name.Substring(5) -replace '\s*[\(\[].*$|\s+-\s.*$', ''); $n.Count -and -not @($n | Where-Object { $asked -notcontains $_ }).Count } | Select-Object -First 1
        if (-not $hit) {                                                                       # second: every asked word is in its name
            $hit = $plays | Where-Object { $n = Split-Words $_.Current.Name.Substring(5); $asked.Count -and -not @($asked | Where-Object { $n -notcontains $_ }).Count } | Select-Object -First 1
        }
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
'Spotify showed no result with that name.'; exit 1                                                       # nothing found
