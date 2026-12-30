param([Parameter(Mandatory)][string] $StreamerBot)
$ErrorActionPreference = 'Stop'
$folder = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $folder | Out-Null
$source = Get-Content -LiteralPath (Join-Path $PSScriptRoot '../streamerbot/Control.cs') -Raw
$csc = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$dir = (Resolve-Path -LiteralPath $StreamerBot).Path
Copy-Item -LiteralPath "$dir\Newtonsoft.Json.dll" -Destination $folder
try {
    $source.Replace('public class CPHInline','public class CPHInline : Streamer.bot.Plugin.Interface.CPHInlineBase').Replace('public bool Execute()', 'public override bool Execute()') |
        Set-Content "$folder\Control.cs" -Encoding utf8
    # A new sub-action references mscorlib and little else, so this must compile without the compiler's defaults.
    & $csc /noconfig /nologo /t:library /platform:x86 "/out:$folder\Check.dll" "/r:$dir\Streamer.bot.Plugin.Interface.dll" "/r:$dir\Newtonsoft.Json.dll" "/r:$dir\Streamer.bot.Common.dll" "$folder\Control.cs"
    if ($LASTEXITCODE) { throw 'Streamer.bot interface check failed' }
    $source.Replace('CPH.', 'FakeHost.').Replace('Call(CPH,', 'Call(new FakeHost(),') | Set-Content "$folder\Control.cs" -Encoding utf8
    & $csc /nologo /platform:x86 "/out:$folder\Harness.exe" "/r:$folder\Newtonsoft.Json.dll" "$folder\Control.cs" "$PSScriptRoot\ControlHarness.cs"
    if ($LASTEXITCODE) { throw 'Harness compile failed' }
    & "$folder\Harness.exe"
    if ($LASTEXITCODE) { throw 'Harness tests failed' }
} finally {
    foreach ($file in 'Harness.exe','Check.dll','Control.cs','Newtonsoft.Json.dll') {
        $path = Join-Path $folder $file
        if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path }
    }
    [IO.Directory]::Delete($folder)
}
