# Installs the krypta command-line client on Windows:
#
#   powershell -c "irm https://getkrypta.com/install.ps1 | iex"
#
# It downloads the binary from the project's GitHub releases, checks it
# against the release's SHA256SUMS, puts it in %USERPROFILE%\.krypta\bin and
# adds that folder to your user PATH. Nothing else is downloaded or run, and
# nothing is sent anywhere but GitHub.
#
#   $env:KRYPTA_VERSION   a release tag such as v0.2.0 (default: the latest)
#   $env:KRYPTA_INSTALL   where to install (default: %USERPROFILE%\.krypta)
#
# Everything is inside one function called on the last line, so a download cut
# off part way runs nothing.

function Install-Krypta {
  $ErrorActionPreference = 'Stop'
  $ProgressPreference = 'SilentlyContinue'
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

  $repo = 'getkrypta/krypta'
  $version = if ($env:KRYPTA_VERSION) { $env:KRYPTA_VERSION } else { 'latest' }
  $installDir = if ($env:KRYPTA_INSTALL) { $env:KRYPTA_INSTALL } else { Join-Path $env:USERPROFILE '.krypta' }
  $binDir = Join-Path $installDir 'bin'

  # Windows on Arm runs the x64 build through its built-in emulation.
  $asset = 'krypta-windows-x64.exe'
  $base = if ($version -eq 'latest') {
    "https://github.com/$repo/releases/latest/download"
  } else {
    "https://github.com/$repo/releases/download/$version"
  }

  $tmp = Join-Path ([IO.Path]::GetTempPath()) ("krypta-" + [Guid]::NewGuid())
  New-Item -ItemType Directory -Path $tmp | Out-Null
  try {
    Write-Host "Downloading $asset ($version)"
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$asset" -OutFile (Join-Path $tmp $asset)
    Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS" -OutFile (Join-Path $tmp 'SHA256SUMS')

    $expected = $null
    foreach ($line in Get-Content (Join-Path $tmp 'SHA256SUMS')) {
      $parts = $line -split '\s+', 2
      if ($parts.Count -eq 2 -and $parts[1].TrimStart('*') -eq $asset) { $expected = $parts[0] }
    }
    if (-not $expected) { throw "SHA256SUMS has no entry for $asset." }
    $actual = (Get-FileHash -Algorithm SHA256 (Join-Path $tmp $asset)).Hash
    if ($actual -ne $expected.ToUpperInvariant()) {
      throw "Checksum mismatch for $asset; nothing was installed."
    }

    New-Item -ItemType Directory -Force -Path $binDir | Out-Null
    Move-Item -Force (Join-Path $tmp $asset) (Join-Path $binDir 'krypta.exe')
  } finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
  }

  Write-Host "Installed krypta to $binDir\krypta.exe"

  $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
  $entries = if ($userPath) { $userPath -split ';' } else { @() }
  if ($entries -notcontains $binDir) {
    $newPath = (@($entries | Where-Object { $_ }) + $binDir) -join ';'
    [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
    Write-Host "Added $binDir to your user PATH."
    Write-Host 'Open a new terminal, then run: krypta signup, or krypta login if you have an account'
  } else {
    Write-Host 'Run: krypta signup, or krypta login if you have an account'
  }
}

Install-Krypta
