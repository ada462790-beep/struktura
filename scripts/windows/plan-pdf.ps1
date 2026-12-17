# Grundrisse des Testprojekts als PDF schreiben und öffnen (Paket 88).
# Aufruf: Rechtsklick > «Mit PowerShell ausführen». Läuft als Mensch: Dateien schreibt
# Struktura nur auf Wunsch eines Menschen, nie auf Wunsch von Claude.
param(
    [string]$Ziel = $PSScriptRoot,
    [switch]$NichtOeffnen
)
$ErrorActionPreference = 'Stop'
$exe = Join-Path $Ziel 'struktura.exe'
$projekt = Join-Path $Ziel 'Testprojekt.stk'
$env:STK_LIBRARY = Join-Path $Ziel 'bibliothek\library.stklib'

function Befehl([string]$name, [hashtable]$eingabe) {
    $json = $eingabe | ConvertTo-Json -Compress
    # Windows PowerShell 5.1 (und pwsh vor 7.3) entfernt sonst die Anführungszeichen
    if ($PSVersionTable.PSVersion -lt [version]'7.3') { $json = $json -replace '"', '\"' }
    $text = (& $exe call $projekt $name $json) -join "`n"
    $text | ConvertFrom-Json
}

foreach ($g in 'EG', '1.OG') {
    $r = Befehl 'view.create_plan' @{ level = "level:$g"; kind = 'floor_plan'; apply = $true }
    if (-not $r.ok -and $r.error.message -notmatch 'gibt es schon') { throw "$g`: $($r.error.message)" }
    $datei = "Plan-$g.pdf"
    $r = Befehl 'pdf.export' @{ view = "view:$g Grundriss"; path = $datei; apply = $true }
    if (-not $r.ok) { throw "$g`: $($r.error.message)" }
    Write-Host "$g -> $($r.result.path) ($($r.result.paper), $($r.result.scale))"
    if (-not $NichtOeffnen) { Invoke-Item $r.result.path }
}
