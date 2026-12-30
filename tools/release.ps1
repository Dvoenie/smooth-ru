param([string]$Version, [int]$WaitMinutes = 30)

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$files = 'Cargo.toml', 'Cargo.lock', 'CHANGELOG.md'
$utf8 = [Text.UTF8Encoding]::new($false)

function Invoke-Step([string]$Program, [string[]]$With) {
    & $Program @With
    if ($LASTEXITCODE -ne 0) { throw "$Program $($With -join ' ') failed" }
}
function Edit-File([string]$Name, [string]$Pattern, [string]$New) {
    $path = Join-Path $PWD $Name
    $text = [IO.File]::ReadAllText($path)
    $find = [regex]::new($Pattern, 'Multiline')
    if (-not $find.IsMatch($text)) { throw "$Name has no line like $Pattern" }
    [IO.File]::WriteAllText($path, $find.Replace($text, $New, 1), $utf8)
}

$own = [regex]::Match([IO.File]::ReadAllText((Join-Path $PWD 'Cargo.toml')), '(?m)^version = "(\d+)\.(\d+)\.(\d+)"')
if (-not $Version) { $Version = '{0}.{1}.{2}' -f $own.Groups[1].Value, $own.Groups[2].Value, (1 + $own.Groups[3].Value) }
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'The version looks like 1.2.3' }
$was = [version]($own.Value -replace '[^\d.]')
if ([version]$Version -le $was) { throw "$Version is not newer than $was" }

if ((git branch --show-current) -ne 'main') { throw 'Releases are made from main' }
if (git status --porcelain) { throw 'There are changes that are not committed' }
Invoke-Step git 'fetch', '--quiet', '--tags', 'origin'
if ((git rev-list --count HEAD..origin/main) -ne '0') { throw 'GitHub has commits that are not here' }
if (git tag --list "v$Version") { throw "v$Version exists already" }

try {
    Edit-File 'CHANGELOG.md' '^## Next\r?$' "## $Version"
    Edit-File 'Cargo.toml' '^version = "[^"]+"' "version = `"$Version`""
    Invoke-Step cargo 'update', '--workspace', '--offline', '--quiet'
    Invoke-Step cargo 'fmt', '--all', '--check'
    Invoke-Step cargo 'clippy', '--workspace', '--all-targets', '--locked', '--', '-Dwarnings'
    Invoke-Step cargo 'test', '--workspace', '--locked'
} catch {
    git checkout --quiet -- $files
    throw
}
Invoke-Step git (@('add') + $files)
Invoke-Step git 'commit', '--quiet', '-m', "Smooth $Version"
Invoke-Step git 'tag', "v$Version"
Invoke-Step git 'push', '--quiet', '--atomic', 'origin', 'main', "v$Version"
Write-Output "v$Version is pushed. GitHub tests, builds and publishes it now."

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { return }
$repo = (git remote get-url origin) -replace '^.*github\.com[:/]' -replace '\.git$'
$end = (Get-Date).AddMinutes($WaitMinutes)
while ((Get-Date) -lt $end) {
    Start-Sleep -Seconds 15
    $run = gh run list --repo $repo --workflow release.yml --branch "v$Version" --limit 1 --json conclusion,url,databaseId | ConvertFrom-Json
    if (-not $run -or -not $run.conclusion) { continue }
    if ($run.conclusion -ne 'success') { throw "The release failed: $($run.url)" }
    Write-Output "Published: https://github.com/$repo/releases/tag/v$Version"
    $built = gh release view "v$Version" --repo $repo --json assets --jq '.assets[].name'
    if ('smooth-arm64.exe' -notin $built) { Write-Warning "smooth-arm64.exe is missing. This builds and adds it: gh run rerun $($run.databaseId) --repo $repo --failed" }
    return
}
throw "GitHub has not finished v$Version after $WaitMinutes minutes: https://github.com/$repo/actions"
