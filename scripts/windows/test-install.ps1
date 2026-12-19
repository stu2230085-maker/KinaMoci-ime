# install.ps1 → 「アプリと機能」の項目 → uninstall.ps1 の流れを、通しで確かめる。この PC には、何も登録しない。
#
# 使い方: scripts\windows\test-install.ps1        失敗があれば、終了コード 1
# やり方: スクリプトを一時のフォルダに写し、登録・サーバー・タスク・入力の設定に触る関数を、偽物に置き換えて動かす。
# Program Files とスタートメニューは一時のフォルダ、「アプリと機能」の項目は一時のキー(HKCU:\Software\KinaMociTest-<乱数>)、
# クラス ID は偽の値にする。偽物に置き換わっていることを確かめてから、install.ps1 を動かす。
#
# 注意: このファイルは「BOM 付きの UTF-8」で保存すること(install.ps1 の説明を参照)。
$ErrorActionPreference = 'Stop'

$script:failed = 0
function Check([bool]$ok, [string]$label) {
    if ($ok) { Write-Host "  OK  $label" }
    else {
        Write-Host "  NG  $label" -ForegroundColor Red; $script:failed++
        # 直前の子プロセスの終了コードと出力を出す(CI で落ちたときに、原因が分かるように)
        Write-Host "      (直前の子プロセスの終了コード: $script:lastCode)"
        if ($script:output) { foreach ($l in ($script:output -split "`r?`n")) { Write-Host "      | $l" } }
    }
}

$id = [guid]::NewGuid().ToString('N').Substring(0, 8)
$tmp = Join-Path ([IO.Path]::GetTempPath()) "kinamoci install test $id"     # 空白を含むパス
$testKey = "HKCU:\Software\KinaMociTest-$id"
$pkg = Join-Path $tmp 'package'
$programFiles = Join-Path $tmp 'Program Files'
$programData = Join-Path $tmp 'ProgramData'
$installRoot = Join-Path $programFiles 'KinaMoci'
$startMenu = Join-Path $programData 'Microsoft\Windows\Start Menu\Programs\KinaMoci'
$powershell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'

$mocks = @'

# ---- test-install.ps1 の偽物(ここから) ----
if (-not $env:KINAMOCI_TEST_ROOT) { throw 'test copy: KINAMOCI_TEST_ROOT is not set' }
$env:ProgramFiles = Join-Path $env:KINAMOCI_TEST_ROOT 'Program Files'
$env:ProgramData = Join-Path $env:KINAMOCI_TEST_ROOT 'ProgramData'
$ClsidKinaMoci = '{00000000-7E57-4000-8000-000000000000}'
$UninstallKeyPath = "$env:KINAMOCI_TEST_KEY\Uninstall"
$UpdateRunKeyPath = "$env:KINAMOCI_TEST_KEY\Run"
$UpdateLinkKeyPath = "$env:KINAMOCI_TEST_KEY\link"
$UpdateAppIdKeyPath = "$env:KINAMOCI_TEST_KEY\AppId"
$UpdateSettingKeyPath = "$env:KINAMOCI_TEST_KEY\Setting"
$StateFile = Join-Path $env:KINAMOCI_TEST_ROOT 'registered.txt'
$env:TEMP = $env:KINAMOCI_TEST_ROOT
$env:APPDATA = Join-Path $env:KINAMOCI_TEST_ROOT 'Roaming'
$env:LOCALAPPDATA = Join-Path $env:KINAMOCI_TEST_ROOT 'Local'
function Test-Admin { return -not $env:KINAMOCI_TEST_UNELEVATED }
# 昇格の代わりに、同じ権限の別のプロセスで動かす(子は、昇格した側として扱う)
function Start-Elevated([string[]]$argList, [switch]$Hidden) {
    if ($env:KINAMOCI_TEST_UAC_CANCELLED) { throw 'The operation was canceled by the user.' }
    $env:KINAMOCI_TEST_UNELEVATED = $null
    $p = Start-Process powershell -ArgumentList $argList -WindowStyle Hidden -PassThru
    $null = $p.Handle
    $env:KINAMOCI_TEST_UNELEVATED = '1'
    return $p
}
function Test-MicrosoftImeAvailable { return $true }
function Get-OtherJapaneseImeCount { if ($env:KINAMOCI_TEST_NO_OTHER_IME) { return 0 }; return 1 }
function Test-SelectedProfile { return $true }
function Get-KinaMociRegistration {
    $dll = if (Test-Path -LiteralPath $StateFile) { (Get-Content -LiteralPath $StateFile -TotalCount 1) } else { $null }
    return [pscustomobject]@{ Com = [bool]$dll; Tip = [bool]$dll; DllPath = $dll; DllExists = [bool]($dll -and (Test-Path -LiteralPath $dll)); Threading = 'Apartment'; Profile = [bool]$dll; Categories = [bool]$dll; Complete = [bool]$dll }
}
function Invoke-Regsvr32([string]$dllPath, [switch]$Unregister) {
    if ($Unregister) {
        if ($env:KINAMOCI_TEST_UNREGISTER_FAILS) { return 5 }
        Remove-Item -LiteralPath $StateFile -ErrorAction SilentlyContinue
        return 0
    }
    if ($env:KINAMOCI_TEST_REGSVR_FAILS) { return 5 }
    Set-Content -LiteralPath $StateFile -Value $dllPath -Encoding UTF8
    return 0
}
function Register-ServerTask([string]$serverExe, [string]$userSid) { Set-Content -LiteralPath (Join-Path $env:KINAMOCI_TEST_ROOT 'task.txt') -Value $serverExe }
function Remove-ServerTask([string]$userSid) { Remove-Item -LiteralPath (Join-Path $env:KINAMOCI_TEST_ROOT 'task.txt') -ErrorAction SilentlyContinue }
function Remove-ServerTasks { return 0 }
function Get-ServerTask { return $null }
function Set-ServerRun([string]$serverExe) { }
function Remove-ServerRun { return $false }
function Get-ServerRun { return $null }
function Invoke-Ctl([string]$ctl, [string[]]$ctlArgs) { return [pscustomobject]@{ Code = 3; Output = 'not running' } }
function Test-ServerRunning([string]$ctl) { return $false }
function Stop-KinaMociServer([string]$ctl) { return $true }
function Stop-LeftoverServer { return -not $env:KINAMOCI_TEST_SERVER_STUCK }
function Start-KinaMociServer([string]$serverExe, [string]$ctl) { return $true }
'@

# 子の PowerShell を動かして、終了コードを返す。出力は $script:output に入れる
function Invoke-Child([string[]]$childArgs, [string]$stdin = $null) {
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { $script:output = $stdin | & $powershell -NoProfile -ExecutionPolicy Bypass @childArgs 2>&1 | Out-String }
    finally { $ErrorActionPreference = $previous }
    $script:lastCode = $LASTEXITCODE
    return $LASTEXITCODE
}

function Install-Package([string[]]$extra = @()) {
    $a = @('-File', (Join-Path $pkg 'scripts\windows\install.ps1'),
        '-Dll', (Join-Path $pkg 'bin\kinamoci_tsf.dll'), '-Server', (Join-Path $pkg 'bin\kinamoci-server.exe'),
        '-Ctl', (Join-Path $pkg 'bin\kinamoci-ctl.exe'), '-DataDir', (Join-Path $pkg 'data'))
    return Invoke-Child ($a + $extra)
}

# setup.exe が読む「##」の行。Get-Reports は、段階・注意・失敗の理由。Get-Details は、記録の欄の行と辞書の番号
function Get-Reports { return @($script:output -split "`r?`n" | Where-Object { $_ -match '^##(STEP|WARN|ERROR) ' }) -join ', ' }
function Get-Details { return @($script:output -split "`r?`n" | Where-Object { $_ -match '^##(LOG|DATA) ' } | ForEach-Object { $_ -replace '^##', '' }) -join ', ' }

# 「アプリと機能」の項目の UninstallString は、設定画面の解除のモード。テストの exe は偽物なので、
# それが動かすもの(インストール先の uninstall.ps1)を、直接動かす
function Uninstall-FromEntry([string[]]$extra = @()) {
    $command = (Get-ItemProperty "$testKey\Uninstall").UninstallString
    if ($command -notmatch '^"([^"]+\\kinamoci-settings\.exe)" --uninstall --lang (ja|en)$') { throw "unexpected UninstallString: $command" }
    $root = Split-Path -Parent (Split-Path -Parent $Matches[1])
    return Invoke-Child (@('-File', (Join-Path $root 'scripts\uninstall.ps1'), '-Clean') + $extra)
}

try {
    $repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
    foreach ($d in 'scripts\windows', 'bin', 'data', 'docs', 'licenses\data') { New-Item -ItemType Directory -Force (Join-Path $pkg $d) | Out-Null }
    New-Item -ItemType Directory -Force $programFiles, $programData | Out-Null
    foreach ($n in 'install.ps1', 'uninstall.ps1', 'status.ps1', 'recover.ps1', 'recover.cmd', 'common.ps1', 'server.ps1', 'appentry.ps1') {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $n) -Destination (Join-Path $pkg 'scripts\windows')
    }
    # appentry.ps1 は、最後に読み込まれるので、ここに足すと、全部の置き換えが効く
    [IO.File]::AppendAllText((Join-Path $pkg 'scripts\windows\appentry.ps1'), $mocks, (New-Object Text.UTF8Encoding $false))
    foreach ($f in 'bin\kinamoci_tsf.dll', 'bin\kinamoci-server.exe', 'bin\kinamoci-ctl.exe', 'bin\kinamoci-settings.exe',
        'data\base-mozc.kmdic', 'data\sudachi.kmdic', 'data\zipcode.kmdic', 'data\english.kmdic', 'data\mozc.kmcon', 'data\lm.kmlm', 'docs\recovery.md', 'licenses\data\NOTICE', 'SOURCE.txt', 'kinamoci.ico') {
        Set-Content -LiteralPath (Join-Path $pkg $f) -Value $f -Encoding ASCII
    }
    Set-Content -LiteralPath (Join-Path $pkg 'VERSION') -Value '9.8.7' -Encoding ASCII
    $env:KINAMOCI_TEST_ROOT = $tmp
    $env:KINAMOCI_TEST_KEY = $testKey

    # 安全の確認: 偽物に置き換わっていなければ、ここで止める(本物の install.ps1 は、昇格を求める)
    $probe = ". '$pkg\scripts\windows\common.ps1'; . '$pkg\scripts\windows\server.ps1'; . '$pkg\scripts\windows\appentry.ps1'; " +
        '@((Test-Admin), $ClsidKinaMoci, $UninstallKeyPath, $UpdateRunKeyPath, $UpdateLinkKeyPath, $UpdateAppIdKeyPath, $UpdateSettingKeyPath, $env:ProgramFiles, $env:APPDATA, $env:LOCALAPPDATA) -join [char]32'    # 5.1 は、引数の中の二重引用符を落とす
    [void](Invoke-Child @('-Command', $probe))
    $expected = "True {00000000-7E57-4000-8000-000000000000} $testKey\Uninstall $testKey\Run $testKey\link $testKey\AppId $testKey\Setting $programFiles $(Join-Path $tmp 'Roaming') $(Join-Path $tmp 'Local')"
    if ($script:output.Trim() -ne $expected) { throw "偽物に置き換わっていないので、止めます: $($script:output)" }

    Write-Host '== 登録に失敗したとき'
    $env:KINAMOCI_TEST_REGSVR_FAILS = '1'
    Check ((Install-Package) -eq 1) '終了コード 1'
    Check (-not (Test-Path "$testKey\Uninstall")) '「アプリと機能」の項目を作らない'
    Check (-not (Test-Path -LiteralPath (Join-Path $installRoot 'scripts'))) 'スクリプトをコピーしない'
    Check (-not (Test-Path -LiteralPath $startMenu)) 'スタートメニューに足さない'
    Remove-Item Env:KINAMOCI_TEST_REGSVR_FAILS

    Write-Host '== 登録'
    $oldCopy = Join-Path $tmp 'KinaMoci-uninstall-1-2'
    New-Item -ItemType Directory -Force $oldCopy | Out-Null
    Set-Content -LiteralPath (Join-Path $oldCopy 'kinamoci-settings.exe') -Value 'old' -Encoding ASCII
    $env:KINAMOCI_TEST_UNELEVATED = '1'
    Check ((Install-Package @('-Report')) -eq 0) '昇格して登録'
    Remove-Item Env:KINAMOCI_TEST_UNELEVATED
    Check (-not (Test-Path -LiteralPath $oldCopy)) '前の解除で残ったコピーを消す'
    $code = Install-Package
    Check ($code -eq 0) "終了コード 0($code)"
    if ($code -ne 0) { Write-Host $script:output }
    $entry = Get-ItemProperty "$testKey\Uninstall" -ErrorAction SilentlyContinue
    Check ($entry.DisplayName -eq 'KinaMoci') '項目の名前'
    Check ($entry.DisplayVersion -eq '9.8.7') '版は、VERSION から'
    Check (($entry.NoModify -eq 1) -and ($entry.NoRepair -eq 1) -and ($entry.EstimatedSize -ge 1)) '変更と修復は出さない。大きさがある'
    Check ($entry.DisplayIcon -eq (Join-Path $installRoot 'kinamoci.ico')) 'アイコン'
    foreach ($f in 'scripts\uninstall.ps1', 'scripts\status.ps1', 'scripts\common.ps1', 'scripts\server.ps1', 'scripts\appentry.ps1',
        'recovery\recover.cmd', 'recovery\recover.ps1', 'docs\recovery.md', 'licenses\data\NOTICE', 'licenses\SOURCE.txt', 'data\sudachi.kmdic', 'data\zipcode.kmdic', 'data\english.kmdic', 'data\lm.kmlm') {
        Check (Test-Path -LiteralPath (Join-Path $installRoot $f)) "コピーした: $f"
    }
    $dll = Get-Content -LiteralPath (Join-Path $tmp 'registered.txt') -TotalCount 1
    Check (Test-Path -LiteralPath (Join-Path (Split-Path -Parent $dll) 'kinamoci-settings.exe')) '設定画面は、DLL と同じフォルダ'
    Check (Test-Path -LiteralPath (Join-Path $startMenu 'KinaMoci の設定.lnk')) 'スタートメニュー: 設定'
    Check (Test-Path -LiteralPath (Join-Path $startMenu 'KinaMoci の復旧.lnk')) 'スタートメニュー: 復旧'
    Check ((Install-Package) -eq 0) 'もう一度登録しても、成功する'

    Write-Host '== 戻り先の入力メソッドがないときは、解除しない'
    $env:KINAMOCI_TEST_NO_OTHER_IME = '1'
    $code = Uninstall-FromEntry
    Check ($code -eq 1) "終了コード 1($code)"
    Check ((Test-Path "$testKey\Uninstall") -and (Test-Path -LiteralPath (Join-Path $installRoot 'data'))) '何も消さない'
    Remove-Item Env:KINAMOCI_TEST_NO_OTHER_IME

    Write-Host '== 「アプリと機能」から解除(インストール先のスクリプトが、自分のフォルダを消す)'
    $code = Uninstall-FromEntry
    Check ($code -eq 0) "終了コード 0($code)"
    if ($code -ne 0) { Write-Host $script:output }
    Check (-not (Test-Path "$testKey\Uninstall")) '項目が消えた'
    Check (-not (Test-Path -LiteralPath $installRoot)) 'インストール先が消えた'
    Check (-not (Test-Path -LiteralPath $startMenu)) 'スタートメニューから消えた'
    Check (-not (Test-Path -LiteralPath (Join-Path $tmp 'registered.txt'))) '登録を消した'

    Write-Host '== 使用中のファイルがあるとき'
    Check ((Install-Package) -eq 0) '登録'
    $dll = Get-Content -LiteralPath (Join-Path $tmp 'registered.txt') -TotalCount 1
    $stream = [IO.File]::Open($dll, 'Open', 'Read', 'None')
    try {
        $code = Uninstall-FromEntry
        Check ($code -eq 0) "終了コード 0($code)"
        Check ($script:output -match '使用中のため残しました') '残ったことを知らせる'
        Check (-not (Test-Path "$testKey\Uninstall")) '項目は消える'
        Check (Test-Path -LiteralPath $dll) '使用中のファイルは残る'
    } finally { $stream.Dispose() }

    # 読み込まれている DLL や実行中の exe と同じで、読めるが、書き換えられない状態にする
    foreach ($case in @(
            @{ Label = '解除のあと、DLL が使用中のまま、同じ版を入れ直す'; Held = @('kinamoci_tsf.dll') },
            @{ Label = '入っていて使用中のまま、同じ版をもう一度入れる'; Held = @('kinamoci_tsf.dll', 'kinamoci-server.exe', 'kinamoci-ctl.exe') })) {
        Write-Host "== $($case.Label)"
        $streams = @($case.Held | ForEach-Object { [IO.File]::Open((Join-Path (Split-Path -Parent $dll) $_), 'Open', 'Read', 'Read') })
        try {
            $code = Install-Package
            Check ($code -eq 0) "終了コード 0($code)"
            if ($code -ne 0) { Write-Host $script:output }
            Check (Test-Path -LiteralPath (Join-Path $tmp 'registered.txt')) '登録した'
        } finally { $streams | ForEach-Object { $_.Dispose() } }
    }

    Write-Host '== 追加のタスクを外して入れる'
    $settingsLink = Join-Path $startMenu 'KinaMoci の設定.lnk'
    $recoveryLink = Join-Path $startMenu 'KinaMoci の復旧.lnk'
    $taskFile = Join-Path $tmp 'task.txt'
    Check ((Install-Package @('-LogonStart', 'off', '-StartMenu', 'off', '-Language', 'en')) -eq 0) '終了コード 0'
    Check (-not (Test-Path -LiteralPath $taskFile)) 'ログオンのときの起動を登録しない(前のものは消す)'
    Check (-not (Test-Path -LiteralPath $settingsLink)) '設定のショートカットを出さない'
    Check (Test-Path -LiteralPath $recoveryLink) '復旧のショートカットは出す'
    $entry = Get-ItemProperty "$testKey\Uninstall"
    Check (($entry.KinaMociLogonStart -eq 0) -and ($entry.KinaMociStartMenu -eq 0) -and ($entry.KinaMociLanguage -eq 'en')) '選択を記録する'
    Check ((Install-Package) -eq 0) '指定せずに入れ直す'
    Check (-not (Test-Path -LiteralPath $taskFile) -and -not (Test-Path -LiteralPath $settingsLink)) '前の選択のまま'
    Check ((Install-Package @('-LogonStart', 'on', '-StartMenu', 'on')) -eq 0) '両方オンにして入れる'
    Check ((Test-Path -LiteralPath $taskFile) -and (Test-Path -LiteralPath $settingsLink)) '登録と設定のショートカットが戻る'

    Write-Host '== 更新の確かめ'
    function Get-UpdateSetting { return (Get-ItemProperty "$testKey\Setting" -ErrorAction SilentlyContinue).UpdateCheck }
    function Get-UpdateRun { return (Get-ItemProperty "$testKey\Run" -ErrorAction SilentlyContinue).KinaMociUpdateCheck }
    $settingsExe = Join-Path (Split-Path -Parent (Get-Content -LiteralPath (Join-Path $tmp 'registered.txt') -TotalCount 1)) 'kinamoci-settings.exe'
    Check ($null -eq (Get-UpdateSetting)) '指定しなければ、本人の設定は書かない(値がなければ「確かめる」)'
    Check ((Get-UpdateRun) -eq "`"$settingsExe`" --check-update") "サインインのときの確かめ: $(Get-UpdateRun)"
    Check ((Get-ItemProperty "$testKey\link").'URL Protocol' -eq '') 'リンクの印'
    Check ((Get-ItemProperty "$testKey\link\shell\open\command").'(default)' -eq "`"$settingsExe`" --link `"%1`"") 'リンクを受けるのは、設定画面の --link(1 つ目の引数)'
    $appId = Get-ItemProperty "$testKey\AppId"
    Check (($appId.DisplayName -eq 'KinaMoci') -and ($appId.IconUri -eq (Join-Path $installRoot 'kinamoci.ico'))) '通知に出す名前とアイコン'
    Set-ItemProperty "$testKey\Run" -Name 'Other' -Value 'x'
    Check (((Install-Package @('-Report', '-UpdateCheck', 'off')) -eq 0) -and ((Get-Details) -match 'LOG update-off')) '「確かめない」で入れる'
    Check (((Get-UpdateSetting) -eq 0) -and (Get-UpdateRun)) '設定だけを変えて、登録は残す'
    Check (((Install-Package) -eq 0) -and ((Get-UpdateSetting) -eq 0)) '指定せずに入れ直すと、前のまま'
    Check (((Install-Package @('-UpdateCheck', 'on')) -eq 0) -and ((Get-UpdateSetting) -eq 1)) '「確かめる」に戻す'
    $packedSettings = Join-Path $pkg 'bin\kinamoci-settings.exe'
    Move-Item -LiteralPath $packedSettings -Destination "$packedSettings.away"
    Check (((Install-Package) -eq 0) -and -not (Get-UpdateRun) -and -not (Test-Path "$testKey\link")) '設定画面のない版を入れたら、登録を消す'
    Move-Item -LiteralPath "$packedSettings.away" -Destination $packedSettings
    Check (((Install-Package) -eq 0) -and (Get-UpdateRun)) '設定画面のある版で、戻る'

    Write-Host '== setup.exe から(昇格した側の段階を中継する)'
    $env:KINAMOCI_TEST_UNELEVATED = '1'
    $code = Install-Package @('-Report')
    Check ($code -eq 0) "終了コード 0($code)"
    if ($code -ne 0) { Write-Host $script:output }
    Check ((Get-Reports) -eq '##STEP check, ##STEP admin, ##STEP copy, ##STEP register, ##STEP finish, ##WARN logonrun, ##STEP server') "段階: $(Get-Reports)"
    Check (Test-Path -LiteralPath (Join-Path $tmp 'KinaMoci-setup.log')) '記録が残る'
    Check ($script:output -match '\[admin\]') '記録に、昇格した側の分も入る'
    $details = Get-Details
    foreach ($line in 'LOG check-files', 'LOG check-ime', 'LOG admin-ok', 'LOG same kinamoci_tsf.dll', 'DATA 1/6, LOG same base-mozc.kmdic', 'DATA 6/6, LOG same lm.kmlm',
        'LOG reg-com, LOG reg-tip, LOG reg-profile, LOG reg-category', 'LOG task-on', 'LOG entry', 'LOG shortcut-recovery, LOG shortcut-settings', 'LOG server-running') {
        Check ($details.Contains($line)) "記録の欄: $line"
    }
    if ($script:failed) { Write-Host $details }
    $env:KINAMOCI_TEST_REGSVR_FAILS = '1'
    $code = Install-Package @('-Report')
    Check ($code -eq 1) "登録に失敗: 終了コード 1($code)"
    # 偽の regsvr32 は、前の DLL の登録し直しにも失敗するので、「戻せなかった」になる
    Check ((Get-Reports) -match '##ERROR unrecovered$') "理由: $(Get-Reports)"
    Remove-Item Env:KINAMOCI_TEST_REGSVR_FAILS
    $env:KINAMOCI_TEST_UAC_CANCELLED = '1'
    $code = Install-Package @('-Report')
    Check (($code -eq 1) -and ((Get-Reports) -match '##ERROR uac$')) "管理者の確認を断った: $(Get-Reports)"
    Remove-Item Env:KINAMOCI_TEST_UAC_CANCELLED
    Remove-Item Env:KINAMOCI_TEST_UNELEVATED

    Write-Host '== 解除で、インストールの記録も消える'
    Check ((Uninstall-FromEntry) -eq 0) '解除'
    Check (-not (Test-Path -LiteralPath $installRoot)) 'インストール先が消えた'
    Check (-not (Get-UpdateRun) -and -not (Test-Path "$testKey\link") -and -not (Test-Path "$testKey\AppId")) '更新の確かめの登録が消えた'
    Check ((Get-ItemProperty "$testKey\Run").Other -eq 'x') 'ほかのアプリの Run は残る'
    Check ((Get-UpdateSetting) -eq 1) '「更新を確かめる」の選択は、ほかの設定と同じく残る'

    # 解除の結果(注意と失敗の理由)だけを見る
    function Get-Outcome { return @($script:output -split "`r?`n" | Where-Object { $_ -match '^##(WARN|ERROR) ' }) -join ', ' }
    Write-Host '== 窓を出さない解除(昇格した側の結果を受け取る)'
    Check ((Install-Package @('-Language', 'en')) -eq 0) '登録'
    Check ((Get-ItemProperty "$testKey\Uninstall").UninstallString -match ' --uninstall --lang en$') '解除の言語は、インストールの言語'
    $env:KINAMOCI_TEST_UNELEVATED = '1'
    $env:KINAMOCI_TEST_UAC_CANCELLED = '1'
    $code = Uninstall-FromEntry @('-Report')
    Check (($code -eq 1) -and ((Get-Outcome) -eq '##ERROR uac')) "管理者の確認を断った($code): $(Get-Outcome)"
    Check (Test-Path -LiteralPath (Join-Path $tmp 'registered.txt')) '登録は残る'
    Remove-Item Env:KINAMOCI_TEST_UAC_CANCELLED
    $env:KINAMOCI_TEST_NO_OTHER_IME = '1'
    $code = Uninstall-FromEntry @('-Report')
    Check (($code -eq 1) -and ((Get-Outcome) -eq '##ERROR noime')) "戻り先がない($code): $(Get-Outcome)"
    Remove-Item Env:KINAMOCI_TEST_NO_OTHER_IME
    $env:KINAMOCI_TEST_UNREGISTER_FAILS = '1'
    $code = Uninstall-FromEntry @('-Report')
    Check (($code -eq 1) -and ((Get-Outcome) -eq '##ERROR register')) "登録が残った($code): $(Get-Outcome)"
    Remove-Item Env:KINAMOCI_TEST_UNREGISTER_FAILS
    $code = Uninstall-FromEntry @('-Report')
    Check (($code -eq 0) -and ((Get-Outcome) -eq '')) "解除($code): $(Get-Outcome)"
    Check (-not (Test-Path -LiteralPath $installRoot)) 'インストール先が消えた(解除の記録も残らない)'
    Check (Test-Path -LiteralPath (Join-Path $tmp 'KinaMoci-uninstall.log')) '本人の記録は残る'
    $details = @($script:output -split "`r?`n" | Where-Object { $_ -match '^##(STEP|LOG) ' } | ForEach-Object { $_ -replace '^##', '' }) -join ', '
    foreach ($line in 'STEP check, LOG check-ime', 'STEP admin, LOG admin-ok, STEP unregister, LOG unregistered', 'STEP remove, LOG shortcuts-removed', 'LOG removed data', 'LOG update-removed', 'LOG entry-removed', 'STEP verify, LOG selected-ok') {
        Check ($details.Contains($line)) "記録の欄: $line"
    }
    if ($script:failed) { Write-Host $details }

    Write-Host '== 学習の記録・打ち間違いの記録・ユーザー辞書も消す(-RemoveUserData)'
    $data = @('Local\KinaMoci\update-state.json', 'Local\KinaMoci\updates\9.9.9\KinaMoci-9.9.9-setup.exe', 'Local\KinaMoci\learning\learning.tsv', 'Local\KinaMoci\learning\learning.tsv.broken', 'Local\KinaMoci\typo-log\typo-log.tsv', 'Local\KinaMoci\typo-log\typo-log.tsv.tmp', 'Local\KinaMoci\typo-log\typo-log.tsv.broken', 'Roaming\KinaMoci\user-dictionary.tsv', 'Roaming\KinaMoci\user-dictionary.tsv.tmp') | ForEach-Object { Join-Path $tmp $_ }
    $others = @('Roaming\KinaMoci\settings.json', 'Local\KinaMoci\log\server.log') | ForEach-Object { Join-Path $tmp $_ }
    function New-FakeData { foreach ($f in $data + $others) { New-Item -ItemType Directory -Force (Split-Path -Parent $f) | Out-Null; Set-Content -LiteralPath $f -Value 'x' } }
    function Get-Existing([string[]]$files) { return @($files | Where-Object { Test-Path -LiteralPath $_ }).Count }
    New-FakeData
    $env:KINAMOCI_TEST_UNELEVATED = $null
    Check ((Install-Package) -eq 0) '登録'
    $env:KINAMOCI_TEST_UNELEVATED = '1'
    Check ((Uninstall-FromEntry @('-Report')) -eq 0) '指定しない解除'
    Check ((Get-Existing $data) -eq $data.Count) '指定しなければ、残す'
    $env:KINAMOCI_TEST_UNELEVATED = $null
    Check ((Install-Package) -eq 0) '登録'
    $env:KINAMOCI_TEST_UNELEVATED = '1'
    $env:KINAMOCI_TEST_UAC_CANCELLED = '1'
    Check ((Uninstall-FromEntry @('-Report', '-RemoveUserData')) -eq 1) '管理者の確認を断った'
    Check ((Get-Existing $data) -eq $data.Count) '解除できなければ、残す'
    Remove-Item Env:KINAMOCI_TEST_UAC_CANCELLED
    $env:KINAMOCI_TEST_SERVER_STUCK = '1'
    $code = Uninstall-FromEntry @('-Report', '-RemoveUserData')
    Check (($code -eq 0) -and ((Get-Outcome) -eq '##WARN datakept')) "サーバーが残った($code): $(Get-Outcome)"
    Check ((Get-Existing $data) -eq $data.Count) 'サーバーが動いたままなら、残す'
    Remove-Item Env:KINAMOCI_TEST_SERVER_STUCK
    $env:KINAMOCI_TEST_UNELEVATED = $null
    Check ((Install-Package) -eq 0) '登録'
    $env:KINAMOCI_TEST_UNELEVATED = '1'
    $code = Uninstall-FromEntry @('-Report', '-RemoveUserData')
    Check (($code -eq 0) -and ((Get-Outcome) -eq '') -and ((Get-Details) -match 'LOG data-removed')) "消した($code): $(Get-Outcome)"
    Check ((Get-Existing $data) -eq 0) '学習の記録・打ち間違いの記録・ユーザー辞書が消えた'
    Check ((Get-Existing $others) -eq $others.Count) '設定とログは残る'
    New-FakeData
    $env:KINAMOCI_TEST_UNELEVATED = $null
    Check ((Install-Package) -eq 0) '登録'
    Check ((Uninstall-FromEntry @('-RemoveUserData')) -eq 0) '管理者のまま解除'
    Check ((Get-Existing $data) -eq 0) '管理者のまま解除しても消える'

    Write-Host '== 窓を出さない解除で、使用中のファイルがある'
    $env:KINAMOCI_TEST_UNELEVATED = $null
    Check ((Install-Package) -eq 0) '登録'
    $dll = Get-Content -LiteralPath (Join-Path $tmp 'registered.txt') -TotalCount 1
    $stream = [IO.File]::Open($dll, 'Open', 'Read', 'None')
    try {
        $env:KINAMOCI_TEST_UNELEVATED = '1'
        $code = Uninstall-FromEntry @('-Report')
        Check (($code -eq 0) -and ((Get-Outcome) -eq '##WARN leftover')) "注意を伝える($code): $(Get-Outcome)"
        Check ($script:output -match '\[admin\]') '記録に、昇格した側の分も入る'
    } finally { $stream.Dispose() }
    Remove-Item Env:KINAMOCI_TEST_UNELEVATED

    Write-Host '== 設定画面がないときの「アンインストール」は、PowerShell'
    Remove-Item -LiteralPath (Join-Path $pkg 'bin\kinamoci-settings.exe')
    Check ((Install-Package) -eq 0) '登録'
    $command = (Get-ItemProperty "$testKey\Uninstall").UninstallString
    Check ($command -match '^"[^"]+" -NoProfile -ExecutionPolicy Bypass -File "([^"]+)" -Clean -Pause$') '-Clean -Pause'
    Check ((Invoke-Child @('-File', $Matches[1], '-Clean', '-Pause') '') -eq 0) '解除できる'
}
finally {
    Remove-Item Env:KINAMOCI_TEST_ROOT, Env:KINAMOCI_TEST_KEY, Env:KINAMOCI_TEST_REGSVR_FAILS, Env:KINAMOCI_TEST_NO_OTHER_IME, Env:KINAMOCI_TEST_UNELEVATED, Env:KINAMOCI_TEST_UAC_CANCELLED, Env:KINAMOCI_TEST_UNREGISTER_FAILS, Env:KINAMOCI_TEST_SERVER_STUCK -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -Path $testKey -Recurse -Force -ErrorAction SilentlyContinue
}

if ($script:failed -gt 0) { Write-Host "失敗: $script:failed 件" -ForegroundColor Red; exit 1 }
Write-Host '全部通りました。' -ForegroundColor Green
