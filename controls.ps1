$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName WindowsBase
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root=[Windows.Automation.AutomationElement]::FromHandle([IntPtr]([long]$env:ORBIT_WINDOW))
if(!$root -or $root.Current.ProcessId -ne [int]$env:ORBIT_PID){exit 2}
$nodes=$root.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition)
$seen=0
foreach($n in $nodes){
 try {
 $a=$n.Current
 if(!$a.IsEnabled -or $a.IsOffscreen -or $a.IsPassword -or $a.ProcessId -ne [int]$env:ORBIT_PID){continue}
 $kind=$a.ControlType.ProgrammaticName.Split('.')[-1]
 if($kind -notin @('Edit','Document','TabItem','RadioButton','CheckBox','TreeItem','ComboBox','Button','MenuItem','ListItem')){continue}
 $name=($a.Name -replace '[\r\n\t]',' ').Trim()
 if($kind -in @('Edit','Document')){$name='Input'}
 if(!$name -or $name.Length -gt 75){continue}
 $id=$n.GetRuntimeId() -join '.'
 if(!$id){continue}
 if(!$env:ORBIT_ID){
 [Console]::WriteLine(('{0}{1}{2}{1}{3}' -f $id,[char]9,$kind,$name))
 if((++$seen) -ge 60){break}
 continue
 }
 if($id -cne $env:ORBIT_ID -or $name -cne $env:ORBIT_NAME -or $kind -cne $env:ORBIT_KIND){continue}
 $op=[int]$env:ORBIT_OP
 if($op -ge 19){
 Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class FireInput {
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern bool GetCursorPos(out Point pos);
 [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int k);
 [StructLayout(LayoutKind.Sequential)] public struct Point {public int x,y;}
 [StructLayout(LayoutKind.Explicit, Size=40)] public struct Input {
  [FieldOffset(0)] public uint type;
  [FieldOffset(8)] public ushort key;
  [FieldOffset(10)] public ushort scan;
  [FieldOffset(12)] public uint flags;
  [FieldOffset(20)] public uint mouseFlags;
 }
 [DllImport("user32.dll")] static extern uint SendInput(uint count,Input[] data,int size);
 public static bool Send(int op,string text,IntPtr h,int x,int y) {
  if(IntPtr.Size!=8 || GetForegroundWindow()!=h) return false;
  foreach(int k in new int[]{1,2,16,17,18,27,91,92}) if(GetAsyncKeyState(k)<0) return false;
  if(op==20){
   Point p;
   if(!GetCursorPos(out p)||p.x!=x||p.y!=y) return false;
   return SendInput(2,new Input[]{new Input{mouseFlags=2},new Input{mouseFlags=4}},40)==2;
  }
  int[] keys={9,27,37,38,39,40,36,35,33,34};
  if(op<21 || op>31) return false;
  bool unicode=op==21;
  int count=unicode?text.Length:1;
  if(count<1||count>512) return false;
  Input[] events=new Input[count*2];
  for(int i=0;i<count;i++){
   Input down=new Input{type=1};
   if(unicode){ if(Char.IsControl(text[i]))return false; down.scan=text[i];down.flags=4; }
   else down.key=(ushort)keys[op-22];
   events[2*i]=down;down.flags|=2;events[2*i+1]=down;
  }
  return SendInput((uint)events.Length,events,40)==events.Length;
 }
}
'@
 $h=[IntPtr]([long]$env:ORBIT_WINDOW)
 [void][FireInput]::SetForegroundWindow($h)
 Start-Sleep -Milliseconds 160
 if([FireInput]::GetForegroundWindow() -ne $h){exit 4}
 $x=0;$y=0
 if($op -in @(19,20)){
  $p=$n.GetClickablePoint()
  $x=[int]$p.X;$y=[int]$p.Y
  if(![FireInput]::SetCursorPos($x,$y)){exit 4}
  Start-Sleep -Milliseconds 120
  $hit=[Windows.Automation.AutomationElement]::FromPoint($p)
 }else{
  if($op -eq 21 -and $kind -notin @('Edit','Document')){exit 4}
  $n.SetFocus()
  Start-Sleep -Milliseconds 100
  $hit=[Windows.Automation.AutomationElement]::FocusedElement
 }
 if(!$hit -or ($hit.GetRuntimeId() -join '.') -cne $id -or $hit.Current.ProcessId -ne [int]$env:ORBIT_PID -or $hit.Current.IsPassword -or !$hit.Current.IsEnabled){exit 4}
 if($op -ne 19 -and ![FireInput]::Send($op,$env:ORBIT_TEXT,$h,$x,$y)){exit 4}
 [Console]::WriteLine('OK')
 exit 0
 }
 $pattern=switch($kind){
 'CheckBox' {[Windows.Automation.TogglePattern]::Pattern}
 'ComboBox' {[Windows.Automation.ExpandCollapsePattern]::Pattern}
 'Button' {[Windows.Automation.InvokePattern]::Pattern}
 'MenuItem' {[Windows.Automation.InvokePattern]::Pattern}
 default {[Windows.Automation.SelectionItemPattern]::Pattern}
 }
 $candidate=$null
 if(!$n.TryGetCurrentPattern($pattern,[ref]$candidate)){exit 5}
 switch($kind){
 'CheckBox' {$n.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle()}
 'ComboBox' {$n.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()}
 'Button' {$n.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()}
 'MenuItem' {$n.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()}
 default {$n.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()}
 }
 [Console]::WriteLine('OK')
 exit 0
 }catch{continue}
}
if($env:ORBIT_ID){exit 3}
