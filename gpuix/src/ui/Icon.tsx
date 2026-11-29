import React from 'react'

import iconFolder from '../../assets/icons/folder.svg' with { type: 'text' }
import iconSearch from '../../assets/icons/search.svg' with { type: 'text' }
import iconList from '../../assets/icons/list.svg' with { type: 'text' }
import iconGitBranch from '../../assets/icons/git-branch.svg' with { type: 'text' }
import iconZap from '../../assets/icons/zap.svg' with { type: 'text' }
import iconBlocks from '../../assets/icons/blocks.svg' with { type: 'text' }
import iconSparkle from '../../assets/icons/sparkle.svg' with { type: 'text' }
import iconSettings from '../../assets/icons/settings.svg' with { type: 'text' }
import iconTerminal from '../../assets/icons/terminal.svg' with { type: 'text' }
import iconPlus from '../../assets/icons/plus.svg' with { type: 'text' }
import iconClose from '../../assets/icons/window-close.svg' with { type: 'text' }
import iconMinimize from '../../assets/icons/window-minimize.svg' with { type: 'text' }
import iconMaximize from '../../assets/icons/window-maximize.svg' with { type: 'text' }
import iconRestore from '../../assets/icons/window-restore.svg' with { type: 'text' }
import iconChevronDown from '../../assets/icons/chevron-down.svg' with { type: 'text' }
import iconChevronRight from '../../assets/icons/chevron-right.svg' with { type: 'text' }
import iconCheck from '../../assets/icons/check.svg' with { type: 'text' }
import iconRotateCcw from '../../assets/icons/rotate-ccw.svg' with { type: 'text' }
import iconFilter from '../../assets/icons/list-filter.svg' with { type: 'text' }
import iconFileDiff from '../../assets/icons/file-diff.svg' with { type: 'text' }
import iconWrench from '../../assets/icons/wrench.svg' with { type: 'text' }
import iconArrowRight from '../../assets/icons/arrow-right.svg' with { type: 'text' }
import iconCopy from '../../assets/icons/copy.svg' with { type: 'text' }
import iconTrash from '../../assets/icons/trash.svg' with { type: 'text' }
import iconPanelLeft from '../../assets/icons/panel-left.svg' with { type: 'text' }
import iconPanelRight from '../../assets/icons/panel-right.svg' with { type: 'text' }

export const ICONS = {
  folder: iconFolder,
  search: iconSearch,
  list: iconList,
  gitBranch: iconGitBranch,
  zap: iconZap,
  blocks: iconBlocks,
  sparkle: iconSparkle,
  settings: iconSettings,
  terminal: iconTerminal,
  plus: iconPlus,
  close: iconClose,
  minimize: iconMinimize,
  maximize: iconMaximize,
  restore: iconRestore,
  chevronDown: iconChevronDown,
  chevronRight: iconChevronRight,
  check: iconCheck,
  rotateCcw: iconRotateCcw,
  filter: iconFilter,
  fileDiff: iconFileDiff,
  wrench: iconWrench,
  play: iconArrowRight,
  copy: iconCopy,
  trash: iconTrash,
  panelLeft: iconPanelLeft,
  panelRight: iconPanelRight,
} as const

export type IconName = keyof typeof ICONS

export interface IconProps {
  name: IconName
  size?: number
  color?: string
}

export function Icon({ name, size = 14, color = '#a1a1aa' }: IconProps) {
  const source = ICONS[name]
  if (!source) return null
  return (
    <svg
      source={source}
      style={{
        width: size,
        height: size,
        flexShrink: 0,
        color,
        pointerEvents: 'none',
      }}
    />
  )
}
