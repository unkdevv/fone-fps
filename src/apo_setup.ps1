# Fone FPS: ativa o Equalizer APO nos fones sem o usuário precisar marcar nada.
# Roda como administrador (um único aviso do Windows). Abre o DeviceSelector do próprio
# Equalizer APO, marca os fones indicados, clica em OK e reinicia o áudio do Windows.
# Se algo não bater, deixa a janela aberta para marcar à mão e registra tudo no log.
param([string]$Targets, [string]$ApoDir, [string]$Log)

function Write-Log($m) { Add-Content -LiteralPath $Log -Value ("[{0:HH:mm:ss}] {1}" -f (Get-Date), $m) -Encoding UTF8 }
function Stop-Setup($result) { Write-Log "RESULT=$result"; exit 0 }
Set-Content -LiteralPath $Log -Value "" -Encoding UTF8

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class FoneMouse {
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public struct POINT { public int X, Y; }
  public static void Click(int x, int y) {
    POINT old; GetCursorPos(out old);
    SetCursorPos(x, y); mouse_event(2, 0, 0, 0, UIntPtr.Zero); mouse_event(4, 0, 0, 0, UIntPtr.Zero);
    System.Threading.Thread.Sleep(60); SetCursorPos(old.X, old.Y);
  }
}
"@
[void][FoneMouse]::SetProcessDPIAware()
$AE = [Windows.Automation.AutomationElement]
$TS = [Windows.Automation.TreeScope]

$wanted = $Targets -split ';' | Where-Object { $_ } | ForEach-Object {
  $p = $_ -split '\|'; [pscustomobject]@{ Conn = $p[0].Trim(); Dev = $p[1].Trim() }
}
Write-Log "alvos: $Targets"

function Get-Items($win) {
  $all = $win.FindAll($TS::Descendants, [Windows.Automation.Condition]::TrueCondition)
  foreach ($e in $all) {
    $c = $e.Current; $r = $c.BoundingRectangle
    if ($r.IsEmpty -or [double]::IsInfinity($r.Top)) { continue }
    [pscustomobject]@{ E = $e; Name = $c.Name; Type = $c.ControlType.ProgrammaticName; R = $r; Y = $r.Top + $r.Height / 2 }
  }
}

function Find-Window($procId) {
  $cond = New-Object Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $procId)
  $AE::RootElement.FindAll($TS::Children, $cond)
}

Get-Process DeviceSelector -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300
$proc = Start-Process -FilePath (Join-Path $ApoDir 'DeviceSelector.exe') -WorkingDirectory $ApoDir -PassThru
$win = $null
for ($i = 0; $i -lt 80 -and -not $win; $i++) {
  Start-Sleep -Milliseconds 250
  $win = Find-Window $proc.Id | Select-Object -First 1
}
if (-not $win) { Stop-Setup 'fail:no-window' }
Start-Sleep -Milliseconds 900

$items = @(Get-Items $win)
foreach ($it in $items) { Write-Log ("{0} | {1} | {2}" -f $it.Type, $it.Name, $it.R) }

# Só a seção "Playback devices": as linhas abaixo do cabeçalho de captura ficam de fora.
$captureY = ($items | Where-Object { $_.Name -match '^Capture' } | Select-Object -First 1).Y
if (-not $captureY) { $captureY = [double]::MaxValue }

$marked = 0
foreach ($t in $wanted) {
  $cells = $items | Where-Object { $_.Name -eq $t.Conn -and $_.Y -lt $captureY }
  foreach ($cell in $cells) {
    $row = $items | Where-Object { [math]::Abs($_.Y - $cell.Y) -lt 5 }
    if (-not ($row | Where-Object { $_.Name -eq $t.Dev })) { continue }
    $toggle = $null
    foreach ($x in @($cell) + @($row)) {
      $pat = $null
      if ($x.E.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$pat)) { $toggle = $pat; break }
    }
    $on = [Windows.Automation.ToggleState]::On
    $isOn = { $toggle -and $toggle.Current.ToggleState -eq $on }
    if (-not (& $isOn)) {
      # A caixinha fica no começo da célula da primeira coluna; o Toggle() da automação
      # não marca itens de árvore do Qt, então o jeito confiável é clicar nela.
      $win.SetFocus()
      Start-Sleep -Milliseconds 150
      [FoneMouse]::Click([int]($cell.R.Left + 9), [int]$cell.Y)
      Start-Sleep -Milliseconds 300
    }
    $state = if ($toggle) { $toggle.Current.ToggleState } else { 'desconhecido' }
    Write-Log "linha: $($t.Conn) / $($t.Dev) (estado: $state)"
    if (-not $toggle -or (& $isOn)) { $marked++ }
    break
  }
}
if ($marked -eq 0) { Stop-Setup 'fail:not-marked' }   # janela fica aberta para marcar à mão

# O botão OK só aparece depois de marcar algo (antes a janela mostra apenas "Close").
$ok = $null
for ($i = 0; $i -lt 20 -and -not $ok; $i++) {
  Start-Sleep -Milliseconds 200
  $ok = @(Get-Items $win) | Where-Object { $_.Type -eq 'ControlType.Button' -and $_.Name -match '^&?OK$' } | Select-Object -First 1
}
if (-not $ok) { Stop-Setup 'fail:no-ok' }
Start-Sleep -Milliseconds 300
[FoneMouse]::Click([int]($ok.R.Left + $ok.R.Width / 2), [int]($ok.R.Top + $ok.R.Height / 2))
Write-Log "OK clicado"

# Avisos depois do OK: recusa o "reiniciar agora" (o áudio é reiniciado logo abaixo) e confirma o resto.
for ($i = 0; $i -lt 60 -and -not $proc.HasExited; $i++) {
  Start-Sleep -Milliseconds 300
  foreach ($dlg in (Find-Window $proc.Id)) {
    if ([Windows.Automation.Automation]::Compare($dlg, $win)) { continue }   # a janela principal não
    $d = @(Get-Items $dlg)
    $text = ($d | ForEach-Object Name) -join ' / '
    $buttons = $d | Where-Object { $_.Type -eq 'ControlType.Button' }
    if (-not $buttons) { continue }
    Write-Log "aviso: $text"
    $pick = if ($text -match 'eboot|einici') { $buttons | Where-Object { $_.Name -match '^&?(No|Não)$' } } else { $buttons | Where-Object { $_.Name -match '^&?(OK|Yes|Sim)$' } }
    $pick = $pick | Select-Object -First 1
    if ($pick) {
      Write-Log "clicando: $($pick.Name)"
      [FoneMouse]::Click([int]($pick.R.Left + $pick.R.Width / 2), [int]($pick.R.Top + $pick.R.Height / 2))
      Start-Sleep -Milliseconds 500
    }
  }
  $proc.Refresh()
}
if (-not $proc.HasExited) { Write-Log "DeviceSelector ainda aberto" }

Write-Log "reiniciando o áudio do Windows"
Restart-Service -Name AudioEndpointBuilder -Force -ErrorAction SilentlyContinue
Start-Service -Name Audiosrv -ErrorAction SilentlyContinue
Stop-Setup 'ok'
