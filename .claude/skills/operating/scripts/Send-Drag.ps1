<#
.SYNOPSIS
	Drags with the left button in the application window, e.g. the scrollbar thumb of the active tab.
	The coordinates are window pixels. The real mouse cursor does not move.
	The scrollbar is 4 px wide at X = 366 (SCROLLBAR_X 364 + 2). Get-Screenshot.ps1 shows where its thumb is.
.EXAMPLE
	.\Send-Drag.ps1 -ProcessId 1234 -FromX 366 -FromY 200 -ToX 366 -ToY 500
#>
param(
	[Parameter(Mandatory)][int]$ProcessId,
	[Parameter(Mandatory)][int]$FromX,
	[Parameter(Mandatory)][int]$FromY,
	[Parameter(Mandatory)][int]$ToX,
	[Parameter(Mandatory)][int]$ToY
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\_Common.ps1"

Send-NemoDrag (Get-NemoWindow $ProcessId 'Application') $FromX $FromY $ToX $ToY
"dragged from ($FromX, $FromY) to ($ToX, $ToY)"
