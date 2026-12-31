# Play in Spotify: always by the song's direct link first; only if that fails, press the app's own Play button (Windows accessibility). No Premium or key needed.
# NOTE: no double quote characters in this file, so it can be passed to powershell as one argument.
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes                                   # Windows accessibility library
[Console]::OutputEncoding = [Text.Encoding]::UTF8                                              # keep accents in song names
$skip = 'by', 'playlist', 'song'                                                               # glue words, not part of a name
function Split-Words($text) { @([regex]::Split($text.ToLower(), '[^\p{L}\p{Nd}]+') | Where-Object { $_ -and $skip -notcontains $_ }) }  # text to small words
function Short-Name($text) { $text -replace '\s*[\(\[].*$|\s+-\s.*$', '' }                     # drop (feat. X) and - Remastered
function Get-App { Get-Process Spotify -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1 }  # Spotify's window

# Start one song by its direct link. Ends the script when the right song runs; else comes back.
function Play-Track($id, $song) {
    $wait = if (Get-Process Spotify -ErrorAction SilentlyContinue) { 4 } else { 10 }           # a closed app needs longer
    $app = Get-App                                                                             # the window
    if ($app -and $app.MainWindowTitle.Contains(' - ')) {                                      # a song is playing: the link would be ignored
        $send = Add-Type -Name Keys -Namespace Islet -PassThru -MemberDefinition ('[DllImport({0}user32.dll{0})] public static extern IntPtr SendMessage(IntPtr w, int m, IntPtr a, IntPtr b);' -f [char]34)  # Windows messages
        [void]$send::SendMessage($app.MainWindowHandle, 0x319, [IntPtr]::Zero, [IntPtr](47 -shl 16))  # tell Spotify alone to pause
        Start-Sleep -Milliseconds 500                                                          # let it stop
    }
    Start-Process ('spotify:track:' + $id + ':play')                                           # unofficial link: opens and starts the song
    $stop = (Get-Date).AddSeconds($wait)                                                       # stop waiting after this
    while ((Get-Date) -lt $stop) {                                                             # watch the window title
        Start-Sleep -Milliseconds 200                                                          # look five times a second
        $title = (Get-App).MainWindowTitle                                                     # Artist - Song while playing
        $at = if ($title) { $title.IndexOf(' - ') } else { -1 }                                # where the song name starts
        if ($at -ge 0 -and $title.Substring($at).ToLower().Contains($song.ToLower())) {        # the right song runs
            'Playing ' + $title + ' on Spotify.'                                               # the sentence for the user
            'ID' + [char]9 + $id + [char]9 + $song                                             # for Islet to remember
            exit 0
        }
    }
}

if ($env:ISLET_TRACK) { Play-Track $env:ISLET_TRACK $env:ISLET_SONG }                          # the id is already known

# No id (or it did not start): open Spotify's search and read the song's own link from the page.
Start-Process ('spotify:search:' + $env:ISLET_QUERY)                                           # open the search (words already encoded)
$auto = [Windows.Automation.AutomationElement]                                                 # short name
function Find-All($app, $type) { @($auto::FromHandle($app.MainWindowHandle).FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition($auto::ControlTypeProperty, $type)))) }  # every control of one kind
$asked = Split-Words $env:ISLET_WORDS                                                          # what the user asked for
$start = Get-Date                                                                              # when the search opened
$tried = $false                                                                                # a link from the page is tried once
while (((Get-Date) - $start).TotalSeconds -lt 15) {                                            # keep looking until the results are there
    Start-Sleep -Milliseconds 250                                                              # look again shortly
    $app = Get-App                                                                             # the window
    if (-not $app) { continue }                                                                # not open yet
    if (-not $tried) {                                                                         # first the direct link
        $links = Find-All $app ([Windows.Automation.ControlType]::Hyperlink)                   # every link on the page
        $urls = @($links | ForEach-Object { try { $_.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value } catch { '' } })  # where each one goes
        for ($i = 0; $i -lt $links.Count; $i++) {                                              # top of the page first
            if ($urls[$i] -notmatch '/track/([A-Za-z0-9]{22})') { continue }                   # not a song
            $id = $Matches[1]                                                                  # the song's id
            $song = Short-Name $links[$i].Current.Name                                         # its name
            $name = Split-Words $song                                                          # as words
            $all = @($name)                                                                    # name words, then artist words
            for ($j = $i + 1; $j -lt $links.Count -and $urls[$j] -match '/artist/'; $j++) { $all += Split-Words $links[$j].Current.Name }  # the artists follow the song
            # sure match: the whole song name was asked AND nothing asked is missing
            if ($name.Count -and -not @($name | Where-Object { $asked -notcontains $_ }).Count -and -not @($asked | Where-Object { $all -notcontains $_ }).Count) {
                $tried = $true                                                                 # only once
                Play-Track $id $song                                                           # ends the script when it works
                break
            }
        }
    }
    if (((Get-Date) - $start).TotalSeconds -lt 2.5) { continue }                               # give the link a moment before using buttons
    $all = Find-All $app ([Windows.Automation.ControlType]::Button)                            # every button
    $bar = $all | Where-Object { $_.Current.Name -eq 'Previous' } | Select-Object -First 1     # marks the bottom player bar
    $limit = if ($bar) { $bar.Current.BoundingRectangle.Y - 40 } else { 100000 }               # results are above the bar
    $plays = @($all | Where-Object { $_.Current.Name -match '^Play ' -and $_.Current.BoundingRectangle.Y -lt $limit } |  # Play buttons with a name
        Sort-Object { $_.Current.BoundingRectangle.Y })                                        # highest first
    # ONLY a button named like the request may be pressed (another one would start a wrong song). First: every word of its name was asked.
    $hit = $plays | Where-Object { $n = Split-Words (Short-Name $_.Current.Name.Substring(5)); $n.Count -and -not @($n | Where-Object { $asked -notcontains $_ }).Count } | Select-Object -First 1
    if (-not $hit) {                                                                           # second: every asked word is in its name
        $hit = $plays | Where-Object { $n = Split-Words $_.Current.Name.Substring(5); $asked.Count -and -not @($asked | Where-Object { $n -notcontains $_ }).Count } | Select-Object -First 1
    }
    if ($hit) {                                                                                # found it
        $hit.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()           # press it without moving the mouse
        Start-Sleep -Milliseconds 1200                                                         # let the song start
        $title = (Get-Process -Id $app.Id).MainWindowTitle                                     # while playing the title is Artist - Song
        if ($title -match ' - ') { 'Playing ' + $title + ' on Spotify.'; exit 0 }              # confirmed
        'Pressed play in Spotify.'; exit 0                                                     # pressed but not confirmed
    }
}
'Spotify showed no result with that name.'; exit 1                                             # nothing found
