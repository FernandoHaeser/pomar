param([Parameter(Mandatory = $true)][string]$Image)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$form = New-Object System.Windows.Forms.Form
$form.FormBorderStyle = 'None'
$form.StartPosition = 'Manual'
$form.Bounds = $bounds
$form.BackgroundImage = [System.Drawing.Image]::FromFile((Resolve-Path $Image))
$form.BackgroundImageLayout = 'Stretch'
$form.ShowInTaskbar = $false
$form.Add_Shown({ $form.Activate() })
[System.Windows.Forms.Application]::Run($form)
