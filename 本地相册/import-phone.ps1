param(
    [switch]$Pause,
    [switch]$SkipRefresh,
    [string]$SourceFolder,
    [string]$LibraryRoot = (Join-Path (Split-Path $PSScriptRoot -Parent) '手机\导入'),
    [string]$ImportState = (Join-Path $PSScriptRoot '数据\手机导入')
)

$ErrorActionPreference = 'Stop'
$deployed = Test-Path -LiteralPath (Join-Path $PSScriptRoot '部署配置.json')
$launcher = Join-Path $PSScriptRoot 'setup_album.py'
if ($deployed -or (Test-Path -LiteralPath $launcher)) {
    $python = Join-Path $PSScriptRoot '.env\Scripts\python.exe'
    if (!$deployed -or !(Test-Path -LiteralPath $launcher -PathType Leaf) -or !(Test-Path -LiteralPath $python -PathType Leaf)) {
        throw '安装目录不完整，请检查部署配置和运行环境。'
    }
}
if (!$SourceFolder -and !$SkipRefresh -and !$PSBoundParameters.ContainsKey('LibraryRoot') -and !$PSBoundParameters.ContainsKey('ImportState')) {
    if ($deployed) {
        & $python -I -X utf8 $launcher sync
    } else {
        $sync = Join-Path $PSScriptRoot '一键同步.py'
        & 'python.exe' -X utf8 -u $sync
    }
    $resultCode = $LASTEXITCODE
    if ($Pause) { [void](Read-Host '按 Enter 关闭窗口') }
    exit $resultCode
}
$library = [IO.Path]::GetFullPath($LibraryRoot)
$state = [IO.Path]::GetFullPath($ImportState)
$baselinePath = Join-Path $library '复制记录\复制清单.csv'
$journalPath = Join-Path $state '已导入.jsonl'
$utf8 = New-Object Text.UTF8Encoding($false)
$baseline = @{}
$known = @{}
$pending = [Collections.Generic.List[object]]::new()
$imported = [Collections.Generic.List[object]]::new()
$failures = [Collections.Generic.List[string]]::new()
$skipped = 0
$scanned = 0
$extensions = @('.jpg','.jpeg','.jpe','.jfif','.tif','.tiff','.png','.webp','.gif','.bmp','.heic','.heif','.dng',
    '.mp4','.mov','.3gp','.3gpp','.3g2','.3gp2','.3gpp2','.mkv','.avi','.m4v','.webm','.mpg','.mpeg','.ts')

function Get-SourceRoot {
    if ($SourceFolder) {
        $source = (Get-Item -LiteralPath $SourceFolder).FullName
        $folder = $shell.Namespace($source)
        if (!$folder) { throw '无法读取测试来源目录。' }
        return $folder
    }

    $phone = $shell.Namespace(17).Items() |
        Where-Object { $_.Name -eq $env:ALBUM_MTP_NAME } | Select-Object -First 1
    if (!$phone) {
        throw '未找到手机，请设置 ALBUM_MTP_NAME。请接上数据线、解锁手机，在 USB 通知中选择“文件传输”，然后重新运行。'
    }
    $volumes = @($phone.GetFolder.Items() | Where-Object { $_.IsFolder })
    $storage = $volumes | Where-Object { $_.Name -match '内部|Internal' } | Select-Object -First 1
    if (!$storage -and $volumes.Count -eq 1) { $storage = $volumes[0] }
    if (!$storage) { throw '手机已连接，但电脑无法读取内部存储。请解锁手机并确认 USB 已选择“文件传输”。' }
    return $storage.GetFolder
}

function Find-Media($folder, [string]$relativeDir) {
    foreach ($entry in $folder.Items()) {
        $name = $entry.Name
        if (!$name -or $name.StartsWith('.') -or $name -match '[\\/:*?"<>|]') { continue }
        $relative = if ($relativeDir) { "$relativeDir\$name" } else { $name }
        if ($entry.IsFolder) {
            if ($name -match '^(Android|cache|caches|thumbnails|thumb|node_modules|复制记录)$') { continue }
            Find-Media $entry.GetFolder $relative
            continue
        }

        if ([IO.Path]::GetExtension($name) -notin $extensions) { continue }
        $script:scanned++
        if ($script:scanned % 1000 -eq 0) { Write-Host "已检查 $script:scanned 个手机文件…" }
        try {
            $bytes = $entry.ExtendedProperty('System.Size')
            if ($null -eq $bytes -or [long]$bytes -le 0) { throw '无法读取有效的文件大小' }
            $bytes = [long]$bytes
        } catch {
            $failures.Add("$relative — $($_.Exception.Message)")
            continue
        }
        $key = "$relative|$bytes"
        if ($baseline.ContainsKey($key)) {
            $script:skipped++
            continue
        }
        $modified = $null
        try {
            $value = $entry.ExtendedProperty('System.DateModified')
            if ($value -is [datetime] -and $value.Year -ge 1990) { $modified = $value }
        } catch {}
        $stamp = if ($modified) { $modified.ToUniversalTime().ToString('o') } else { '' }
        if ($known.ContainsKey("$key|$stamp")) {
            $script:skipped++
            continue
        }
        $pending.Add([pscustomobject]@{
            ShellItem = $entry; Relative = $relative; Name = $name; Size = $bytes
            Modified = $modified; Key = "$key|$stamp"
        })
    }
}

function Wait-ForCopy([string]$path, [long]$size) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $lastLength = -1L
    do {
        $file = Get-Item -LiteralPath $path -ErrorAction SilentlyContinue
        if ($file) {
            if ($file.Length -eq $size) {
                try {
                    $handle = [IO.File]::Open($path, 'Open', 'Read', 'None')
                    $handle.Dispose()
                    return
                } catch [IO.IOException] {}
            }
            if ($file.Length -ne $lastLength) {
                $lastLength = $file.Length
                $timer.Restart()
            }
        }
        Start-Sleep -Milliseconds 200
    } while ($timer.Elapsed.TotalSeconds -lt 45)
    throw '传输 45 秒无进展或文件大小不匹配'
}

function Set-LibraryFile($entry, [string]$staged) {
    $target = Join-Path $library $entry.Relative
    $parent = Split-Path $target -Parent
    [void][IO.Directory]::CreateDirectory($parent)
    $hash = $null
    $suffix = 0
    while (Test-Path -LiteralPath $target) {
        $existing = Get-Item -LiteralPath $target
        if (!$existing.PSIsContainer -and $existing.Length -eq $entry.Size) {
            if (!$hash) { $hash = (Get-FileHash -LiteralPath $staged -Algorithm SHA256).Hash }
            if ((Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -eq $hash) {
                return [pscustomobject]@{ Path = $target; Added = $false }
            }
        }
        $suffix++
        $extension = [IO.Path]::GetExtension($entry.Name)
        $stem = [IO.Path]::GetFileNameWithoutExtension($entry.Name)
        $target = Join-Path $parent "$stem（导入 $suffix）$extension"
    }
    if ($entry.Modified) { [IO.File]::SetLastWriteTime($staged, $entry.Modified) }
    [IO.File]::Move($staged, $target)
    return [pscustomobject]@{ Path = $target; Added = $true }
}

function Update-Album {
    if ($deployed) {
        $basePath = (Split-Path $PSScriptRoot -Parent).TrimEnd('\') + '\'
        $targetPath = $library.TrimEnd('\') + '\'
        if (!$targetPath.StartsWith($basePath, [StringComparison]::OrdinalIgnoreCase)) {
            throw '导入目录不在当前图库，未刷新。'
        }
        & $python -I -X utf8 $launcher rescan
        if ($LASTEXITCODE -ne 0) { throw '刷新未完成，请检查原生版图库。' }
        $prefix = $targetPath.Substring($basePath.Length).Replace('\','/')
        $indexPath = Join-Path $PSScriptRoot '数据\索引.json'
        $rows = ConvertFrom-Json -InputObject ([IO.File]::ReadAllText($indexPath, $utf8))
        $indexed = @{}
        foreach ($row in $rows.PSObject.Properties) { $indexed[$row.Value.path] = $row.Value.size }
        foreach ($media in $imported) {
            if ($indexed[($prefix + $media.Relative)] -ne $media.Size) { throw '导入项尚未全部编入索引，请重新扫描。' }
        }
        Write-Host '电脑相册已刷新。'
        return
    }
    $url = 'http://127.0.0.1:18764'
    try {
        $null = Invoke-RestMethod "$url/api/library" -TimeoutSec 2
    } catch {
        $app = Join-Path $PSScriptRoot 'app.py'
        Start-Process -FilePath 'pythonw.exe' -ArgumentList ('"{0}" --no-browser' -f $app) -WindowStyle Hidden
    }

    $deadline = (Get-Date).AddMinutes(3)
    $requested = $false
    do {
        $info = $null
        try { $info = Invoke-RestMethod "$url/api/library" -TimeoutSec 4 } catch {}
        if ($info) {
            $prefix = ''
            $basePath = $info.root.TrimEnd('\') + '\'
            if ($library.StartsWith($basePath, [StringComparison]::OrdinalIgnoreCase)) {
                $prefix = $library.Substring($basePath.Length).Replace('\','/') + '/'
            }
            if (($info.root -ne $library -and !$prefix) -or !$info.token) {
                throw '现有相册服务使用的是另一个目录，无法刷新。'
            }
            if (!$info.scanning -and !$requested) {
                $null = Invoke-RestMethod "$url/api/rescan" -Method Post -Headers @{
                    'X-Album-Token' = $info.token
                } -ContentType 'application/json' -Body '{}' -TimeoutSec 5
                $requested = $true
            } elseif (!$info.scanning -and $info.ready -and $requested) {
                $indexed = @{}
                foreach ($media in $info.items) { $indexed[$media.path] = $media.size }
                $missing = @($imported | Where-Object { $indexed[($prefix + $_.Relative)] -ne $_.Size })
                if ($missing.Count -eq 0) {
                    Start-Process "$url/"
                    Write-Host '电脑相册已刷新，正在浏览器中打开。'
                    return
                }
            }
        }
        Start-Sleep -Milliseconds 750
    } while ((Get-Date) -lt $deadline)
    throw '等待相册索引刷新超时，可在相册左侧点击“扫描新增文件”。'
}

$exitCode = 0
$lock = $null
try {
    if (!(Test-Path -LiteralPath $library -PathType Container)) { throw "找不到相册目录：$library" }
    if (![IO.Path]::GetPathRoot($library).Equals([IO.Path]::GetPathRoot($state), [StringComparison]::OrdinalIgnoreCase)) {
        throw '导入暂存目录必须和相册位于同一磁盘。'
    }
    [void][IO.Directory]::CreateDirectory($state)
    try { $lock = [IO.File]::Open((Join-Path $state '导入锁'), 'OpenOrCreate', 'ReadWrite', 'None') }
    catch [IO.IOException] { throw '已有导入正在运行，请等上一个窗口完成。' }
    $shell = New-Object -ComObject Shell.Application
    $root = Get-SourceRoot

    if (Test-Path -LiteralPath $baselinePath) {
        foreach ($row in (Import-Csv -LiteralPath $baselinePath -Encoding UTF8)) {
            if ($row.RelativePath -and [long]$row.Size -gt 0) {
                $baseline[($row.RelativePath.Replace('/', '\') + '|' + [long]$row.Size)] = $true
            }
        }
    }
    if (Test-Path -LiteralPath $journalPath) {
        foreach ($line in [IO.File]::ReadLines($journalPath, $utf8)) {
            if ([string]::IsNullOrWhiteSpace($line)) { continue }
            try {
                $record = ConvertFrom-Json -InputObject $line
                if ($record.key) { $known[$record.key] = $true }
            } catch { Write-Warning '已忽略一条不完整的历史记录。' }
        }
    }
    Write-Host '正在检查手机里的照片和视频…'
    Find-Media $root ''
    $android = $root.ParseName('Android')
    if ($android) {
        $media = $android.GetFolder.ParseName('media')
        if ($media) { Find-Media $media.GetFolder 'Android\media' }
    }
    Write-Host "已检查 $scanned 个文件，已导入 $skipped 个，待检查或复制 $($pending.Count) 个。"
    $space = [IO.DriveInfo]::new([IO.Path]::GetPathRoot($library)).AvailableFreeSpace
    $needed = ($pending | Measure-Object -Property Size -Sum).Sum
    if ($needed -gt $space) { throw '目标磁盘空间不足，请腾出空间后再运行。' }

    $consecutiveFailures = 0
    $number = 0
    foreach ($entry in $pending) {
        $number++
        Write-Progress -Activity '从手机导入相册' -Status "$number / $($pending.Count)  $($entry.Name)" -PercentComplete ($number / $pending.Count * 100)
        $stage = Join-Path $state ([Guid]::NewGuid().ToString('N'))
        [void][IO.Directory]::CreateDirectory($stage)
        $staged = Join-Path $stage $entry.Name
        try {
            $shell.Namespace($stage).CopyHere($entry.ShellItem, 1556)
            Wait-ForCopy $staged $entry.Size
            $marks = Join-Path $PSScriptRoot '数据\已删除指纹'
            if (Test-Path -LiteralPath $marks -PathType Container) {
                $sha = (Get-FileHash -LiteralPath $staged -Algorithm SHA256).Hash.ToLowerInvariant()
                if (Get-ChildItem -LiteralPath $marks -File -Filter "$sha.*.skip") {
                    $skipped++
                    Remove-Item -LiteralPath $staged
                    [IO.Directory]::Delete($stage)
                    continue
                }
            }
            $result = Set-LibraryFile $entry $staged
            $relativeTarget = $result.Path.Substring($library.TrimEnd('\').Length + 1).Replace('\', '/')
            if ($result.Added) {
                $imported.Add([pscustomobject]@{ Relative = $relativeTarget; Size = $entry.Size })
            } else { $skipped++ }
            $record = @{ key = $entry.Key; target = $relativeTarget; importedAt = (Get-Date).ToString('o') } |
                ConvertTo-Json -Compress
            [IO.File]::AppendAllText($journalPath, "`n$record`n", $utf8)
            $known[$entry.Key] = $true
            $consecutiveFailures = 0
            if (Test-Path -LiteralPath $staged -PathType Leaf) { Remove-Item -LiteralPath $staged }
            [IO.Directory]::Delete($stage)
        } catch {
            $failures.Add("$($entry.Relative) — $($_.Exception.Message)")
            Write-Warning $failures[$failures.Count - 1]
            $consecutiveFailures++
            if ($consecutiveFailures -ge 3) {
                Write-Warning "连续传输失败，已停止。还剩 $($pending.Count - $number) 个文件未尝试，下次运行会继续。"
                break
            }
        }
    }
    Write-Progress -Activity '从手机导入相册' -Completed
    Write-Host "本次新增 $($imported.Count) 个文件，跳过 $skipped 个，失败 $($failures.Count) 个。"
    if ($failures.Count) {
        $log = Join-Path $state ('失败-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.txt')
        [IO.File]::WriteAllLines($log, $failures, $utf8)
        Write-Host "失败记录：$log"
        $exitCode = 1
    }
    if (!$SkipRefresh) {
        Write-Host '正在更新电脑相册…'
        try { Update-Album } catch {
            Write-Warning "已复制的文件仍在电脑上。$($_.Exception.Message)"
            $exitCode = 1
        }
    }
} catch {
    Write-Host $_.Exception.Message -ForegroundColor Red
    $exitCode = 1
} finally {
    if ($lock) { $lock.Dispose() }
    if ($Pause) { [void](Read-Host '按 Enter 关闭窗口') }
}
exit $exitCode
