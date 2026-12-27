# Shared by the other scripts here. Each takes the gcloud configuration to use, and the project that is only for this.

$ErrorActionPreference = 'Stop'

# Runs gcloud and gives its output. It stops the script if gcloud fails, unless -AllowFailure is given.
function Invoke-Cloud {
    param([string[]] $Arguments, [switch] $AllowFailure)
    $all = $Arguments + @("--project=$Project", "--configuration=$Configuration", '--quiet')
    $output = & gcloud @all 2>&1
    $code = $LASTEXITCODE
    $errors = $output | Where-Object { $_ -is [System.Management.Automation.ErrorRecord] }
    if ($code -ne 0 -and -not $AllowFailure) {
        throw "gcloud $($Arguments[0..3] -join ' ') failed with $code`: $($errors -join ' ')"
    }
    $output | Where-Object { $_ -isnot [System.Management.Automation.ErrorRecord] }
}

$Bucket = "$Project-runs"
$Account = "machine@$Project.iam.gserviceaccount.com"
$Zone = 'us-central1-a'
