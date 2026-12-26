#Requires -Version 7.2
<#
.SYNOPSIS
    Capture unpacked ZMAEE applets with isolated saves and return one result per file.
.DESCRIPTION
    Gallery uses the recipes in docs/Game-Compatibility.md. Other profiles
    run the same input on every package, including those under theme/.
    Supply an empty output directory for new collections and review captures
    before publishing. A completed run can still have guest call failures.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$GameDirectory,
    [string]$OutputDirectory,
    [string]$Binary,
    [ValidateSet('Gallery', 'Idle', 'Control', 'Keys', 'Extended')]
    [string]$Profile = 'Gallery',
    [ValidateRange(1, 32)]
    [int]$ThrottleLimit = 4
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
if (!(Test-Path -LiteralPath $GameDirectory -PathType Container)) {
    throw "Game directory not found: $GameDirectory"
}
$root = (Get-Item -LiteralPath $GameDirectory).FullName
$apps = @(Get-ChildItem -LiteralPath $root -Filter '*.app' -File -Recurse | Sort-Object FullName)
if (!$apps.Count) { throw "No .app files under $root" }
$duplicates = $apps | Group-Object BaseName | Where-Object Count -gt 1
if ($duplicates) {
    throw "Duplicate app filenames. Run these trees separately: $($duplicates.Name -join ', ')"
}

if (!$OutputDirectory) {
    if ($Profile -ne 'Gallery') { throw 'Specify -OutputDirectory for a comparison run.' }
    $OutputDirectory = Join-Path $repo 'docs/images/catalog'
}
$outputPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)
$output = [IO.Directory]::CreateDirectory($outputPath).FullName

if (!$Binary) {
    Push-Location $repo
    try {
        cargo build --release -p zmaeeemu-tools --bin zmaee_regress
        if ($LASTEXITCODE) { throw 'Release build failed.' }
        $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
        $exe = if ($IsWindows) { 'zmaee_regress.exe' } else { 'zmaee_regress' }
        $Binary = (Resolve-Path -LiteralPath (Join-Path $target "release/$exe")).Path
    } finally {
        Pop-Location
    }
}
$runner = (Get-Item -LiteralPath $Binary).FullName

$keys = '20:down:25;22:up:25;40:down:25;42:up:25;55:down:14;58:up:14'
$extended = $keys + ';90:down:25;92:up:25;120:down:25;122:up:25;150:down:25;152:up:25;180:down:25;182:up:25;210:down:25;212:up:25'
$soft = '20:down:10;22:up:10;60:down:10;62:up:10;100:down:25;102:up:25;140:down:10;142:up:10;180:down:25;182:up:25;210:down:25;212:up:25'
$recipes = @{
    Menu     = @{ Frames = 75; Keys = '20:down:10;22:up:10;40:down:14;42:up:14' }
    Splash   = @{ Frames = 10 }
    Idle     = @{ Frames = 30 }
    Control  = @{ Frames = 75 }
    Keys     = @{ Frames = 75; Keys = $keys }
    Extended = @{ Frames = 240; Keys = $extended }
    Soft     = @{ Frames = 240; Keys = $soft }
}
$late = @('000003ff', '00000414', '0000042b', '00000432', '00000438', '00000439', '0000043f', '00000448',
          '0000044a', '0000044c', '00000458', '00000466', '00000472', '00000474', '0000048a',
          '0000048d', '000004a6', '000004eb', '00000502', '0000050b', '0000050d',
          '0000072b', '00000731', '00000733', '00000734')
$softKeys = @('0000070b', '0000070c', '0000070f', '00000710', '00000712',
              '00000713', '00000714', '00000715', '00000716', '00000719',
              '0000071a', '0000071c', '0000071d', '0000071f', '00000720')

$work = Join-Path $repo "tmp/work/screenshots-$([guid]::NewGuid())"
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $rows = $apps | ForEach-Object -Parallel {
        $ErrorActionPreference = 'Stop'
        $app = $_
        $id = $app.BaseName.ToLowerInvariant()
        $mode = $using:Profile
        if ($mode -eq 'Gallery') {
            $mode = 'Keys'
            if ($id -in $using:softKeys) { $mode = 'Soft' }
            if ($id -in $using:late) { $mode = 'Extended' }
            if ($id -in '000003e8', '00000424', '00000425', '00000501', '0000050c', '00000516', '000005ec', '000005ed', '000005ef', '000005f9', '00001b62', '00001b63') {
                $mode = 'Control'
            }
            if ($id -in '000004d1', '0000138a') { $mode = 'Menu' }
            if ($id -eq '000007cf') { $mode = 'Splash' }
        }
        $recipe = ($using:recipes)[$mode]
        $stage = Join-Path $using:work ([guid]::NewGuid().ToString())
        $arguments = @($app.FullName, '--frames', $recipe.Frames, '--save-dir',
                       (Join-Path $stage 'saves'), '--shots', $stage)
        if ($recipe['Keys']) { $arguments += @('--keys', $recipe['Keys']) }

        # One process per package keeps a failed boot out of the next replay.
        $result = & $using:runner @arguments 2>&1
        $summary = $result | Where-Object { $_ -match '^[01]/1 applets booted,' }
        if ($LASTEXITCODE -or !$summary -or
            ($result -join "`n") -notmatch '(?m)^.+?\s+(ok|FAIL)\s+\d+/\d+\s+(\d+)') {
            throw "Runner failed for $id. $result"
        }
        $booted = $Matches[1] -eq 'ok'
        $failures = [int]$Matches[2]
        $varied = $summary -match ', 1 non-uniform frames$'
        $capture = $null
        # Keep flat frames, prefilled forms and sensitive scenes out of the gallery.
        if ($booted -and ($using:Profile -ne 'Gallery' -or
                ($varied -and $id -notin '00000437', '00000451', '00000494', '000004ca', '000004cd', '00000508', '00000bb9'))) {
            $capture = Join-Path $using:output "$id.png"
            Copy-Item -LiteralPath (Join-Path $stage "$($app.Directory.Name).png") -Destination $capture
        }
        [pscustomobject]@{
            Package = $app.Name
            Recipe = $mode
            Booted = $booted
            Failures = if ($booted) { $failures }
            Varied = $varied
            Screenshot = $capture
        }
    } -ThrottleLimit $ThrottleLimit
    if (@($rows).Count -ne $apps.Count) { throw 'Incomplete batch. Review the runner errors.' }
    $rows | Sort-Object Package
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force
}
