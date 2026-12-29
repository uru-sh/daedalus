# Every PowerShell script of the repository can be read. Running them needs Windows.
$bad = 0
foreach ($file in (git ls-files '*.ps1')) {
  $errors = $null
  [void][System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path $file), [ref]$null, [ref]$errors)
  foreach ($e in $errors) { "${file}:$($e.Extent.StartLineNumber): $($e.Message)"; $bad = 1 }
}
exit $bad
