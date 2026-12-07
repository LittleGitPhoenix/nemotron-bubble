# Named click targets of the application window: tab and center point in window pixels.
# They mirror the layout constants in src/ui/application_window/*.rs (window 404 x 822).
# UPDATE THIS TABLE WHENEVER THE LAYOUT CHANGES, then check each changed entry with a screenshot.
#
# The Dictation and Settings tabs scroll. Their entries are in content coordinates (the position at
# scroll offset 0), and Invoke-Target.ps1 scrolls the tab to the top or bottom first. Everything on the
# Dictation tab depends on the number of profiles and on the active profile's model and output (see
# Get-DictationTargets), so Invoke-Target.ps1 computes it from the instance's settings.json.

$script:SettingsTabMaxScroll = 359 # SETTINGS_CONTENT_BOTTOM (1139) - SETTINGS_VIEW_BOTTOM (780)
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

	# Dictation tab: the model notice is drawn in window coordinates and keeps the tab from scrolling.
	'Notice:Close'         = @{ Tab = 'Dictation'; X = 348; Y = 614 } # the ✕ of the model notice (shown when the selected model is missing)

	# Settings tab (content coordinates), in five sections (src/ui/application_window/settings_tab.rs).
	# Microphone (heading 132): the device button 44 px below the heading.
	'Microphone'           = @{ Tab = 'Settings'; X = 196; Y = 192 } # opens a popup menu
	# App (heading 232): the theme row 278, switches 327 and 376, the Updates row 425.
	'Theme'                = @{ Tab = 'Settings'; X = 294; Y = 300 } # opens a popup menu
	'Updates:CheckNow'     = @{ Tab = 'Settings'; X = 294; Y = 447 }
	'Updates:State'        = @{ Tab = 'Settings'; X = 100; Y = 455 } # opens the update panel while a version is available
	# Floating bubble (heading 488): rows from 534, the display button in row 632, waveform 681, position 730.
	'BubbleDisplay'        = @{ Tab = 'Settings'; X = 294; Y = 654 } # opens a popup menu
	# Speech engine (heading 951): Processing 997 with its segments 60 px below, the Preload switch 1083.
	'Processing:CPU'       = @{ Tab = 'Settings'; X = 92; Y = 1057 }
	'Processing:GPU'       = @{ Tab = 'Settings'; X = 196; Y = 1057 }
	'Processing:Auto'      = @{ Tab = 'Settings'; X = 300; Y = 1057 }
}

# The bubble position picker (96 x 42 px at 256,733 in the row at 730, cells of 32 x 18 px), in
# BubblePosition::ALL order: the top row left to right, then the bottom row.
$spotNames = @('TopLeft', 'TopCenter', 'TopRight', 'BottomLeft', 'BottomCenter', 'BottomRight')
for ($i = 0; $i -lt $spotNames.Count; $i++)
{
	$script:Targets["BubblePosition:$($spotNames[$i])"] = @{ Tab = 'Settings'; X = 272 + 32 * ($i % 3); Y = 742 + 18 * [Math]::Floor($i / 3) }
}

# The switches of the Settings tab with their row tops (SETTINGS_TAB_TOGGLES), switch center
# 22 px below the row top.
$toggleRows = [ordered]@{
	'StartWithWindows'       = 327
	'AutoUpdate'             = 376
	'FloatingBubble'         = 534
	'BubbleClickOpensWindow' = 583
	'Waveform'               = 681
	'Sounds'                 = 839
	'TrayAnimation'          = 888
	'Preload'                = 1083
}
foreach ($toggle in $toggleRows.GetEnumerator())
{
	$script:Targets["Toggle:$($toggle.Key)"] = @{ Tab = 'Settings'; X = 329; Y = $toggle.Value + 22 }
}

# The Dictation tab as dictation_layout() places it for the settings in $Settings (the parsed
# settings.json, missing keys take the app's defaults): the profile rows, the model list and the rows
# below it, which follow the active profile. Returns the targets and the tab's maximum scroll offset.
function Get-DictationTargets($Settings)
{
	# The active profile holds the dictation settings. A settings.json from before profiles (or one
	# written by Start-Nemotron -Settings for a first start) has them at the top level.
	$profiles = @($Settings.profiles | Where-Object { $_ })
	$active = $Settings
	if ($profiles.Count -gt 0)
	{
		$index = [Math]::Min([int]$Settings.active_profile, $profiles.Count - 1)
		$active = $profiles[$index]
	}
	$profileCount = [Math]::Max(1, $profiles.Count)
	$model = if ($active.model) { $active.model } else { 'english' }
	$output = if ($active.output) { $active.output } else { 'live' }
	$refineOnStop = if ($null -ne $active.refine_on_stop) { [bool]$active.refine_on_stop } else { $true }
	# Predefined shows the language row unless its folder holds an English model, assumed here.
	$multilingual = $model -in @('multilingual', 'unified-multilingual', 'predefined')
	$unified = $model -in @('unified-english', 'unified-multilingual')

	$targets = [ordered]@{}
	# Profiles: rows of 54 px from 178. A click on the name selects the profile, the chip at the
	# right of the summary line captures its shortcut, the ✕ on the name line removes it (only shown
	# with more than one profile). The + at the right of the Profiles heading adds one.
	for ($i = 0; $i -lt $profileCount; $i++)
	{
		$rowTop = 178 + 54 * $i
		$targets["Profile:$($i + 1)"] = @{ Tab = 'Dictation'; X = 150; Y = $rowTop + 17 }
		$targets["Profile:$($i + 1):Shortcut"] = @{ Tab = 'Dictation'; X = 320; Y = $rowTop + 38 }
		$targets["Profile:$($i + 1):Delete"] = @{ Tab = 'Dictation'; X = 335; Y = $rowTop + 16 }
	}
	$targets['NewProfile'] = @{ Tab = 'Dictation'; X = 335; Y = 142 }

	# The model list: the section is $shift below 230, rows of 78 px from 48 px below its top, in
	# ModelChoice::ALL order. A click left of the download button selects the model. The downloadable
	# models have their button (Download, Update, Resume, Retry, Cancel) 54 px below the row top.
	$shift = 178 + 54 * $profileCount + 14 - 230
	$targets['CheckForUpdates'] = @{ Tab = 'Dictation'; X = 277; Y = 250 + $shift }
	$modelNames = @('NemotronEnglish', 'NemotronMultilingual', 'UnifiedEnglish', 'UnifiedMultilingual', 'Predefined')
	for ($i = 0; $i -lt $modelNames.Count; $i++)
	{
		$rowTop = 278 + $shift + 78 * $i
		$targets["Model:$($modelNames[$i])"] = @{ Tab = 'Dictation'; X = 120; Y = $rowTop + 20 }
		if ($i -lt 4)
		{
			$targets["Download:$($modelNames[$i])"] = @{ Tab = 'Dictation'; X = 324; Y = $rowTop + 54 }
		}
	}

	# Options (only with a language or refining), Output and Recording below the model list.
	$optionsTop = 278 + $shift + 5 * 78 + 14
	$y = $optionsTop + 46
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
	$outputTop = if ($multilingual -or $unified) { $y + 14 } else { $optionsTop }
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
