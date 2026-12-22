Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Win -Name U -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern uint MapVirtualKey(uint c, uint t);
[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr h);
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr h, int n);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(System.IntPtr h, System.Text.StringBuilder s, int n);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
'@
[Win.U]::SetProcessDPIAware() | Out-Null
function Baja([byte]$vk) { [Win.U]::keybd_event($vk, [Win.U]::MapVirtualKey($vk, 0), 0, [UIntPtr]::Zero) }
function Sube([byte]$vk) { [Win.U]::keybd_event($vk, [Win.U]::MapVirtualKey($vk, 0), 2, [UIntPtr]::Zero) }
function Toca([byte[]]$vks) { foreach ($v in $vks) { Baja $v; Start-Sleep -Milliseconds 25 }; [array]::Reverse($vks); foreach ($v in $vks) { Sube $v; Start-Sleep -Milliseconds 25 } }
function Delante { $s = New-Object Text.StringBuilder 256; [Win.U]::GetWindowText([Win.U]::GetForegroundWindow(), $s, 256) | Out-Null; $s.ToString() }
function Al-Frente($p) {
  for ($i = 0; $i -lt 40; $i++) {
    $p.Refresh()
    if ($p.MainWindowHandle -ne [IntPtr]::Zero) {
      Baja 0x12; Sube 0x12
      [Win.U]::ShowWindow($p.MainWindowHandle, 9) | Out-Null
      [Win.U]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
      Start-Sleep -Milliseconds 300
      if ([Win.U]::GetForegroundWindow() -eq $p.MainWindowHandle) { return $true }
    }
    Start-Sleep -Milliseconds 200
  }
  return $false
}
function Foto($ruta) {
  $r = [Windows.Forms.SystemInformation]::VirtualScreen
  $b = New-Object Drawing.Bitmap $r.Width, $r.Height
  $g = [Drawing.Graphics]::FromImage($b)
  $g.CopyFromScreen($r.Location, [Drawing.Point]::Empty, $r.Size)
  $b.Save($ruta); $g.Dispose(); $b.Dispose()
}
