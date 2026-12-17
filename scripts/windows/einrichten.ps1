# Struktura-Testversion einrichten (Paket 88).
# Aufruf: Doppelklick auf 1-EINRICHTEN.cmd (startet dieses Skript ohne Skript-Sperre).
# Legt den Ordner Struktura-Test im Benutzerordner an (Programm, Bibliothek, Testprojekt,
# Zugangsdatei) und trägt Struktura auf Nachfrage in Claude Desktop ein.
param(
    [string]$Ziel = (Join-Path $env:USERPROFILE 'Struktura-Test'),
    [switch]$OhneClaude
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$hier = $PSScriptRoot

function Schritt([string]$text) { Write-Host "`n» $text" -ForegroundColor Cyan }
function Schreibe([string]$pfad, [string]$text) {
    # UTF-8 ohne BOM, sonst lehnt Claude Desktop die Datei ab
    [IO.File]::WriteAllText($pfad, $text, (New-Object Text.UTF8Encoding $false))
}

Schritt "Ordner $Ziel"
New-Item -ItemType Directory -Force $Ziel | Out-Null
Copy-Item (Join-Path $hier 'struktura.exe'), (Join-Path $hier 'plan-pdf.ps1'), (Join-Path $hier '2-PLAN-PDF.cmd'), (Join-Path $hier 'LIESMICH.md') $Ziel -Force
$exe = Join-Path $Ziel 'struktura.exe'
$bibliothek = Join-Path $Ziel 'bibliothek\library.stklib'
$projekt = Join-Path $Ziel 'Testprojekt.stk'
$zugang = Join-Path $Ziel 'zugang.json'
$env:STK_LIBRARY = $bibliothek

Schritt 'Kataloge in die Bibliothek'
$kataloge = @(Get-ChildItem (Join-Path $hier 'kataloge\*.json') | ForEach-Object { $_.FullName })
& $exe library import @kataloge
if ($LASTEXITCODE -ne 0) { throw 'Katalogimport fehlgeschlagen' }

Schritt 'Testprojekt (EG mit 4 Räumen, 1.OG leer)'
if (Test-Path $projekt) {
    Write-Host 'Testprojekt.stk gibt es schon, bleibt wie es ist.'
} else {
    & $exe fixture (Join-Path $hier 'start.cmds.jsonl') $projekt
    if ($LASTEXITCODE -ne 0) { throw 'Testprojekt konnte nicht angelegt werden' }
}

Schritt 'Zugang für Claude'
# Claude arbeitet als Agent mit Stufe «uebernehmen» im Modus «ausfuehren»: Änderungen gelten
# sofort, jede bleibt mit history.undo rückgängig. Dateien (PDF) schreibt nur der Mensch
# (plan-pdf.ps1). Für Vorschläge zum Bestätigen: "mode": "vorschlagen".
$token = [guid]::NewGuid().ToString('N')
Schreibe $zugang (@{
    token = $token
    principal = 'claude-desktop'
    kind = 'agent'
    level = 'uebernehmen'
    mode = 'ausfuehren'
    profiles = @('platzieren')
} | ConvertTo-Json)

$server = [ordered]@{
    command = $exe
    args = @('mcp', '--project', $projekt, '--token-file', $zugang)
    env = @{ STK_LIBRARY = $bibliothek }
}

if (-not $OhneClaude) {
    Schritt 'Claude Desktop'
    $orte = @(Join-Path $env:APPDATA 'Claude\claude_desktop_config.json')
    # Store-Version von Claude Desktop liest ihre Einstellungen aus dem Paketordner
    Get-ChildItem (Join-Path $env:LOCALAPPDATA 'Packages') -Directory -Filter 'Claude_*' -ErrorAction SilentlyContinue |
        ForEach-Object { $orte += Join-Path $_.FullName 'LocalCache\Roaming\Claude\claude_desktop_config.json' }
    # neuere Store-Versionen: Einstellungen unter %LOCALAPPDATA%\Claude-Data\claude_<id>
    Get-ChildItem (Join-Path $env:LOCALAPPDATA 'Claude-Data') -Directory -Filter 'claude_*' -ErrorAction SilentlyContinue |
        ForEach-Object { $orte += Join-Path $_.FullName 'claude_desktop_config.json' }
    $ja = Read-Host 'Struktura in Claude Desktop eintragen? (j/n)'
    if ($ja -match '^[jJyY]') {
        foreach ($ort in $orte) {
            $ordner = Split-Path $ort
            if (-not (Test-Path $ordner) -and $ort -ne $orte[0]) { continue }
            New-Item -ItemType Directory -Force $ordner | Out-Null
            $cfg = [pscustomobject]@{}
            if (Test-Path $ort) {
                # erste Sicherung behalten, auch wenn die Einrichtung nochmals läuft
                if (-not (Test-Path "$ort.vor-struktura")) { Copy-Item $ort "$ort.vor-struktura" }
                $alt = Get-Content $ort -Raw
                if ($alt.Trim()) { $cfg = $alt | ConvertFrom-Json }
            }
            if (-not $cfg.PSObject.Properties['mcpServers']) {
                $cfg | Add-Member -NotePropertyName mcpServers -NotePropertyValue ([pscustomobject]@{})
            }
            $cfg.mcpServers | Add-Member -NotePropertyName struktura -NotePropertyValue ([pscustomobject]$server) -Force
            Schreibe $ort ($cfg | ConvertTo-Json -Depth 20)
            Write-Host "eingetragen: $ort"
        }
        Write-Host 'Claude Desktop ganz beenden (auch im Infobereich) und neu starten.' -ForegroundColor Yellow
    }
}

Schritt 'Fertig'
Write-Host "Ordner: $Ziel"
Write-Host 'Pläne als PDF: im Ordner 2-PLAN-PDF.cmd doppelklicken.'
if (-not $OhneClaude) { Start-Process explorer.exe $Ziel }
if (-not $OhneClaude) { Read-Host 'Enter zum Schliessen' | Out-Null }
