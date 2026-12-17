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

[Console]::OutputEncoding = [Text.Encoding]::UTF8
$eingabe = Join-Path $env:TEMP 'struktura-eingabe.json'

function Befehl([string]$name, [hashtable]$werte) {
    # Eingabe über eine Datei: Windows PowerShell 5.1 verliert sonst die Anführungszeichen
    [IO.File]::WriteAllText($eingabe, ($werte | ConvertTo-Json -Compress), (New-Object Text.UTF8Encoding $false))
    $text = (& $exe call $projekt $name "@$eingabe" 2>&1) -join "`n"
    try { $text | ConvertFrom-Json } catch { throw "$name`: $text" }
}

foreach ($g in 'EG', '1.OG') {
    $r = Befehl 'view.create_plan' @{ level = "level:$g"; kind = 'floor_plan'; apply = $true }
    if (-not $r.ok -and $r.error.message -notmatch 'gibt es schon') { throw "$g`: $($r.error.message)" }
    $datei = "Plan-$g.pdf"
    $r = Befehl 'pdf.export' @{ view = "view:$g Grundriss"; path = $datei; apply = $true }
    if (-not $r.ok) { throw "$g`: $($r | ConvertTo-Json -Depth 5)" }
    Write-Host "$g -> $($r.result.path) ($($r.result.paper), $($r.result.scale))"
    if (-not $NichtOeffnen) { Invoke-Item $r.result.path }
}
