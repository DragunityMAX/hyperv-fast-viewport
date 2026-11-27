#Requires -RunAsAdministrator
param(
    [switch]$Unregister,
    [string]$VmName
)

$ServiceGuid = "b4d8e2a1-7c3f-4e92-9a1d-6f0c8e5b2d41"
$RegRoot = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Virtualization\GuestCommunicationServices"
$ServiceKey = Join-Path $RegRoot $ServiceGuid

if ($Unregister) {
    if (Test-Path $ServiceKey) {
        Remove-Item -Path $ServiceKey -Force
        Write-Host "Unregistered hyperv-fast-viewport service GUID: $ServiceGuid"
    } else {
        Write-Host "Service GUID not registered: $ServiceGuid"
    }
    exit 0
}

if (-not (Test-Path $ServiceKey)) {
    New-Item -Path $ServiceKey -Force | Out-Null
}
New-ItemProperty -Path $ServiceKey -Name "ElementName" -Value "hyperv-fast-viewport" -PropertyType String -Force | Out-Null
Write-Host "Registered hyperv-fast-viewport service GUID: $ServiceGuid"

if ($VmName) {
    $vm = Get-VM -Name $VmName -ErrorAction Stop
    Write-Host "VM '$VmName' GUID: $($vm.Id.Guid)"
}
