Add-Type -AssemblyName System.Windows.Forms
$form = New-Object System.Windows.Forms.Form
$form.Text = "PomarTestWindow"
$form.Width = 500
$form.Height = 300
$form.StartPosition = 'CenterScreen'
$form.Add_Shown({ $form.Activate() })
[System.Windows.Forms.Application]::Run($form)
