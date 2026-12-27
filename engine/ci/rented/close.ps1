# close.ps1: downloads what a machine left, checks it, and lists what could still cost something.
#
# With -End it also deletes the bucket and unlinks the project from billing. Then nothing in it can be billed.

param(
    [Parameter(Mandatory)] [string] $Configuration,
    [Parameter(Mandatory)] [string] $Project,
    [Parameter(Mandatory)] [string] $Name,
    [Parameter(Mandatory)] [string] $Folder,
    [switch] $End
)
. "$PSScriptRoot/common.ps1"

# What can be billed: everything of these kinds, in every region.
function Get-Leftover {
    foreach ($kind in 'instances', 'disks', 'snapshots', 'images', 'addresses', 'machine-images', 'instant-snapshots') {
        $extra = if ($kind -eq 'images') { @('--no-standard-images') } else { @() }
        Invoke-Cloud (@('compute', $kind, 'list', '--format=value(name)') + $extra) | Where-Object { $_ } |
            ForEach-Object { "$kind`: $_" }
    }
}

New-Item -ItemType Directory -Force $Folder | Out-Null
Invoke-Cloud @('storage', 'rsync', '--recursive', "gs://$Bucket/out/$Name", $Folder) | Out-Null

$isComplete = Test-Path "$Folder/complete"
$sums = "$Folder/results/SHA256SUMS"
$bad = 0
if (Test-Path $sums) {
    foreach ($line in Get-Content $sums) {
        $wanted, $file = $line -split '\s+\*?', 2
        $path = Join-Path "$Folder/results" $file
        if (-not (Test-Path $path) -or (Get-FileHash $path).Hash -ne $wanted) { $bad++; "differs: $file" }
    }
    "downloaded: $((Get-Content $sums | Measure-Object).Count) files, $bad of them missing or different"
}
"the machine sent everything: $isComplete"

$left = @(Get-Leftover)
if ($left) { 'still there:'; $left } else { 'no machine, disk, snapshot, image or address is left' }

if ($End) {
    if ($left) { throw 'something is left, so billing stays on until it is deleted' }
    if (-not $isComplete -or $bad) { throw 'the download is not complete, so the bucket stays' }
    Invoke-Cloud @('storage', 'rm', '--recursive', "gs://$Bucket") | Out-Null
    & gcloud billing projects unlink $Project "--configuration=$Configuration" --quiet | Out-Null
    $state = & gcloud billing projects describe $Project "--configuration=$Configuration" '--format=value(billingEnabled)'
    "billing is on: $state"
}
