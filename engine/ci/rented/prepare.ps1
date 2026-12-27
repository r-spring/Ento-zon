# prepare.ps1: sets up a new, empty Google Cloud project for rented machines. Run it once for each project.
#
# The project has to exist, with billing linked and the compute, iam and storage services on.
# A machine gets an account that can do two things: use one bucket, and delete machines of this project.

param(
    [Parameter(Mandatory)] [string] $Configuration,
    [Parameter(Mandatory)] [string] $Project
)
. "$PSScriptRoot/common.ps1"

Invoke-Cloud @('storage', 'buckets', 'create', "gs://$Bucket", '--location=us-central1', '--uniform-bucket-level-access',
    '--public-access-prevention', '--soft-delete-duration=0')
Invoke-Cloud @('iam', 'service-accounts', 'create', 'machine', '--display-name=Rented machine')
Invoke-Cloud @('iam', 'roles', 'create', 'deleteOwnMachine', '--title=Delete a rented machine',
    '--permissions=compute.instances.delete')

# A new account can take a moment to be known everywhere.
foreach ($try in 1..10) {
    Invoke-Cloud @('storage', 'buckets', 'add-iam-policy-binding', "gs://$Bucket", "--member=serviceAccount:$Account",
        '--role=roles/storage.objectUser') -AllowFailure | Out-Null
    if ($LASTEXITCODE -eq 0) { break }
    Start-Sleep -Seconds 3
}
if ($LASTEXITCODE -ne 0) { throw 'the machine got no access to the bucket' }
& gcloud projects add-iam-policy-binding $Project "--member=serviceAccount:$Account" `
    "--role=projects/$Project/roles/deleteOwnMachine" '--condition=None' "--configuration=$Configuration" --quiet | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'the machine got no right to delete itself' }

# Nobody signs in to a machine, so nothing needs to reach one from outside.
Invoke-Cloud @('compute', 'firewall-rules', 'list', '--format=value(name)') | Where-Object { $_ } | ForEach-Object {
    Invoke-Cloud @('compute', 'firewall-rules', 'delete', $_)
}
"ready: $Project"
