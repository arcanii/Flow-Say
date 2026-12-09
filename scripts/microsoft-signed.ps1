#Requires -Version 7
# Microsoft's own signature on a file the Windows download carries, for
# scripts\app-release.ps1, which dot-sources this: Windows' Authenticode
# check of its signature, a signer of Microsoft Corporation's, and a chain
# that ends at a Microsoft root pinned here by thumbprint. The pinned
# SHA-256s say a file is the one chosen; this says it's Microsoft's, which
# matters most once its source can't be looked at again: Microsoft made
# its ONNX Runtime repository private on 2026-11-18 while it looked into
# malicious content in its GitHub organization.
#
#   . scripts\microsoft-signed.ps1; Assert-MicrosoftSigned <file>

$microsoftSignedScript = $PSCommandPath

# Microsoft Root Certificate Authority 2011, which onnxruntime.dll 1.31.0
# and the Visual C++ runtime 14.52's four DLLs all chain to (2026-11-19).
# A file chaining to any other root is refused, naming it, to be looked at
# and pinned here only once it's known to be Microsoft's.
$microsoftRoots = @('8F43288AD272F3103B6FB1428485EA3014C0BCFE')

function Assert-MicrosoftSigned([string]$Path) {
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne 'Valid') {
        throw "$Path isn't signed by Microsoft: its signature is $($signature.Status) ($($signature.StatusMessage))"
    }
    $signer = $signature.SignerCertificate
    if ($signer.Subject -notmatch '(^|,\s*)O=Microsoft Corporation(,|$)') {
        throw "$Path is signed by $($signer.Subject), not Microsoft Corporation"
    }
    # Windows checked the signature and its chain above; this finds the
    # chain's root, to hold it to the pinned ones.
    $chain = [System.Security.Cryptography.X509Certificates.X509Chain]::new()
    try {
        $chain.ChainPolicy.RevocationMode = [System.Security.Cryptography.X509Certificates.X509RevocationMode]::NoCheck
        [void]$chain.Build($signer)
        $root = $chain.ChainElements[$chain.ChainElements.Count - 1].Certificate
    } finally {
        $chain.Dispose()
    }
    if ($microsoftRoots -notcontains $root.Thumbprint) {
        throw "$Path's signature chains to $($root.Subject) ($($root.Thumbprint)), not a Microsoft root pinned in $microsoftSignedScript"
    }
    $name = { param($c) $c.GetNameInfo([System.Security.Cryptography.X509Certificates.X509NameType]::SimpleName, $false) }
    Write-Host "  $(Split-Path -Leaf $Path): signed by $(& $name $signer), from $(& $name $root)"
}
