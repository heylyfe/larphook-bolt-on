param([string]$Folder=(Split-Path -Parent $PSScriptRoot))
$ErrorActionPreference='Stop'
if (!(Get-Command python -ErrorAction SilentlyContinue)){throw 'Python missing. Install Python with numpy and scipy.'}
python -B -c "import numpy,scipy"
if ($LASTEXITCODE){throw 'Python, numpy or scipy missing. Install Python and run python -m pip install numpy scipy'}
python -B "$PSScriptRoot/render.py" $Folder
if ($LASTEXITCODE){throw 'Audio build failed. See diagnostic above.'}
python -B "$PSScriptRoot/magazines.py" (Join-Path $Folder 'reloads')
if ($LASTEXITCODE){throw 'Magazine build failed. Check reloads and its REPORT.md. See diagnostic above.'}
