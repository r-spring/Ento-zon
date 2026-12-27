# start.ps1: rents one machine, which runs the given scripts and then deletes itself.
#
# Google deletes it after -Limit in any case, with its disk, whatever happens here or on the machine.
# To send a further script to a running machine, copy it to in/NAME/ in the bucket. An object in/NAME/finish ends it.

param(
    [Parameter(Mandatory)] [string] $Configuration,
    [Parameter(Mandatory)] [string] $Project,
    [Parameter(Mandatory)] [string] $Name,
    [Parameter(Mandatory)] [string] $MachineType,
    [Parameter(Mandatory)] [string] $Limit,
    [Parameter(Mandatory)] [string[]] $Send,
    [int] $DiskGigabytes = 20,
    [int] $IdleMinutes = 20,
    [string] $Processor = ''
)
. "$PSScriptRoot/common.ps1"

Invoke-Cloud (@('storage', 'cp') + $Send + "gs://$Bucket/in/$Name/") | Out-Null

$create = @('compute', 'instances', 'create', $Name, "--zone=$Zone", "--machine-type=$MachineType",
    "--max-run-duration=$Limit", '--instance-termination-action=DELETE', '--provisioning-model=STANDARD',
    '--image-family=ubuntu-2404-lts-amd64', '--image-project=ubuntu-os-cloud',
    "--boot-disk-size=${DiskGigabytes}GB", '--boot-disk-type=pd-balanced', '--boot-disk-auto-delete',
    "--service-account=$Account", '--scopes=cloud-platform',
    "--metadata=bucket=$Bucket,idle-minutes=$IdleMinutes,block-project-ssh-keys=true",
    "--metadata-from-file=startup-script=$PSScriptRoot/machine.sh",
    '--format=value(name,status,scheduling.maxRunDuration.seconds,scheduling.instanceTerminationAction,terminationTimestamp,disks[0].autoDelete)')
if ($Processor) { $create += "--min-cpu-platform=$Processor" }
Invoke-Cloud $create
