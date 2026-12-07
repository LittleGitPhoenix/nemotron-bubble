# Named click targets of the application window: tab and center point in window pixels.
# They mirror the layout constants in src/ui/application_window/*.rs (window 404 x 822).
# UPDATE THIS TABLE WHENEVER THE LAYOUT CHANGES, then check each changed entry with a screenshot.
#
# The Dictation and Settings tabs scroll. Their entries are in content coordinates (the position at
# scroll offset 0), and Invoke-Target.ps1 scrolls the tab to the top or bottom first. The rows of the
# Dictation tab below the model list depend on the selected model and output (see
# Get-DictationTargets), so Invoke-Target.ps1 computes them from the instance's settings.json.

$script:SettingsTabMaxScroll = 259 # SETTINGS_CONTENT_BOTTOM (1039) - SETTINGS_VIEW_BOTTOM (780)
$script:ViewBottom = 780          # rows whose center lies below this need the tab scrolled down

$script:Targets = [ordered]@{
	# frame (all tabs)
	'Close'                = @{ Tab = $null; X = 370; Y = 34 }
	'Tab:History'          = @{ Tab = $null; X = 80; Y = 93 }
	'Tab:Dictation'        = @{ Tab = $null; X = 201; Y = 93 }
	'Tab:Settings'         = @{ Tab = $null; X = 322; Y = 93 }
	'Footer:Update'        = @{ Tab = $null; X = 345; Y = 799 } # the pill of an available update, opens the update panel

	# Update panel (over the card of any tab while it is open, callout top 236)
	'Update:Now'           = @{ Tab = $null; X = 202; Y = 439 } # Update now / Retry, and Cancel while downloading
	'Update:Skip'          = @{ Tab = $null; X = 123; Y = 481 }
	'Update:Later'         = @{ Tab = $null; X = 278; Y = 481 }
	'Update:ReleaseNotes'  = @{ Tab = $null; X = 120; Y = 355 } # opens the release page in the browser

	# History tab (copy icons move with the list, only the first one is fixed)
	'Trash'                = @{ Tab = 'History'; X = 336; Y = 142 }
	'Copy:First'           = @{ Tab = 'History'; X = 46; Y = 177 }

	# Dictation tab, fixed part (content coordinates)
	'Processing:CPU'       = @{ Tab = 'Dictation'; X = 92; Y = 192 }
	'Processing:GPU'       = @{ Tab = 'Dictation'; X = 196; Y = 192 }
	'Processing:Auto'      = @{ Tab = 'Dictation'; X = 300; Y = 192 }
	'CheckForUpdates'      = @{ Tab = 'Dictation'; X = 277; Y = 250 }
	'Notice:Close'         = @{ Tab = 'Dictation'; X = 348; Y = 614 } # the ✕ of the model notice (shown when the selected model is missing)

	# Settings tab (content coordinates), in four sections (src/ui/application_window/settings_tab.rs).
	# Input (heading 132): the shortcut row 178, the microphone row 227 with its button 44 px below.
	'Shortcut'             = @{ Tab = 'Settings'; X = 277; Y = 200 } # starts or cancels the key capture
	'Microphone'           = @{ Tab = 'Settings'; X = 196; Y = 287 } # opens a popup menu
	# Floating bubble (heading 327): rows from 373, the display button in row 520.
	'BubbleDisplay'        = @{ Tab = 'Settings'; X = 294; Y = 542 } # opens a popup menu
	# App (heading 790): the theme row 836, switches 885 and 934, the Updates row 983.
	'Theme'                = @{ Tab = 'Settings'; X = 294; Y = 858 } # opens a popup menu
	'Updates:CheckNow'     = @{ Tab = 'Settings'; X = 294; Y = 1005 }
	'Updates:State'        = @{ Tab = 'Settings'; X = 100; Y = 1013 } # opens the update panel while a version is available
}

# The model list of the Dictation tab: rows of 78 px from 278, in ModelChoice::ALL order. A click
# left of the download button selects the model. The downloadable models have their button
# (Download, Update, Resume, Retry, Cancel) at the right, 54 px below the row top.
$modelNames = @('NemotronEnglish', 'NemotronMultilingual', 'UnifiedEnglish', 'UnifiedMultilingual', 'Predefined')
for ($i = 0; $i -lt $modelNames.Count; $i++)
{
	$rowTop = 278 + 78 * $i
	$script:Targets["Model:$($modelNames[$i])"] = @{ Tab = 'Dictation'; X = 120; Y = $rowTop + 20 }
	if ($i -lt 4)
	{
		$script:Targets["Download:$($modelNames[$i])"] = @{ Tab = 'Dictation'; X = 324; Y = $rowTop + 54 }
	}
}

# The bubble position picker (96 x 42 px at 256,474 in the row at 471, cells of 32 x 18 px), in
# BubblePosition::ALL order: the top row left to right, then the bottom row.
$spotNames = @('TopLeft', 'TopCenter', 'TopRight', 'BottomLeft', 'BottomCenter', 'BottomRight')
for ($i = 0; $i -lt $spotNames.Count; $i++)
{
	$script:Targets["BubblePosition:$($spotNames[$i])"] = @{ Tab = 'Settings'; X = 272 + 32 * ($i % 3); Y = 483 + 18 * [Math]::Floor($i / 3) }
}

# The switches of the Settings tab with their row tops (SETTINGS_TAB_TOGGLES), switch center
# 22 px below the row top.
$toggleRows = [ordered]@{
	'FloatingBubble'         = 373
	'BubbleClickOpensWindow' = 422
	'Waveform'               = 569
	'Sounds'                 = 678
	'TrayAnimation'          = 727
	'StartWithWindows'       = 885
	'AutoUpdate'             = 934
}
foreach ($toggle in $toggleRows.GetEnumerator())
{
	$script:Targets["Toggle:$($toggle.Key)"] = @{ Tab = 'Settings'; X = 329; Y = $toggle.Value + 22 }
}

# The rows of the Dictation tab below the model list, as dictation_layout() places them for the
# settings in $Settings (the parsed settings.json, missing keys take the app's defaults). Returns
# the targets and the tab's maximum scroll offset.
function Get-DictationTargets($Settings)
{
	$model = if ($Settings.model) { $Settings.model } else { 'english' }
	$output = if ($Settings.output) { $Settings.output } else { 'live' }
	$refineOnStop = if ($null -ne $Settings.refine_on_stop) { [bool]$Settings.refine_on_stop } else { $true }
	# Predefined shows the language row unless its folder holds an English model, assumed here.
	$multilingual = $model -in @('multilingual', 'unified-multilingual', 'predefined')
	$unified = $model -in @('unified-english', 'unified-multilingual')

	$targets = [ordered]@{}
	$y = 682 + 46 # options_top (model rows bottom 668 + 14) plus the heading
	if ($multilingual)
	{
		$targets['Language'] = @{ Tab = 'Dictation'; X = 282; Y = $y + 22 } # opens a popup menu
		$y += 49
	}
	if ($unified)
	{
		$targets['Toggle:Refine'] = @{ Tab = 'Dictation'; X = 329; Y = $y + 22 }
		$y += 49
	}
	$targets['Toggle:Preload'] = @{ Tab = 'Dictation'; X = 329; Y = $y + 22 }
	$y += 49
	$outputTop = $y + 14
	$targets['Output:Live'] = @{ Tab = 'Dictation'; X = 92; Y = $outputTop + 60 }
	$targets['Output:Paste'] = @{ Tab = 'Dictation'; X = 196; Y = $outputTop + 60 }
	$targets['Output:Clipboard'] = @{ Tab = 'Dictation'; X = 300; Y = $outputTop + 60 }
	$y = $outputTop + 86
	if ($output -eq 'live' -and -not ($unified -and $refineOnStop))
	{
		$targets['Toggle:AlsoCopy'] = @{ Tab = 'Dictation'; X = 329; Y = $y + 22 }
		$y += 49
	}
	$enterStops = $y + 14 + 46
	$targets['Toggle:EnterStops'] = @{ Tab = 'Dictation'; X = 329; Y = $enterStops + 22 }
	$targets['AutoStop'] = @{ Tab = 'Dictation'; X = 308; Y = $enterStops + 49 + 22 } # opens a popup menu
	$contentBottom = $enterStops + 49 + 49 + 12
	[pscustomobject]@{ Targets = $targets; MaxScroll = [Math]::Max(0, $contentBottom - $script:ViewBottom) }
}
