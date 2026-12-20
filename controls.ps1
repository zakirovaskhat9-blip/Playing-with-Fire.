$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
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
 if($kind -notin @('TabItem','RadioButton','CheckBox','TreeItem','ComboBox','Button','MenuItem','ListItem')){continue}
 $name=($a.Name -replace '[\r\n\t]',' ').Trim()
 if(!$name -or $name.Length -gt 75){continue}
 $id=$n.GetRuntimeId() -join '.'
 if(!$id){continue}
 if(!$env:ORBIT_ID){
 [Console]::WriteLine(('{0}{1}{2}{1}{3}' -f $id,[char]9,$kind,$name))
 if((++$seen) -ge 60){break}
 continue
 }
 if($id -cne $env:ORBIT_ID -or $name -cne $env:ORBIT_NAME -or $kind -cne $env:ORBIT_KIND){continue}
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
