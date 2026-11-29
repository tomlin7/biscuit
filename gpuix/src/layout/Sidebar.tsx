import React from 'react'
import { FileTreeExplorer } from '../workspace/FileTreeExplorer'
import { SearchPanel, type SearchHit } from '../search/SearchPanel'
import { OutlinePanel, type OutlineSymbol } from '../lsp/OutlinePanel'
import { ScmPanel } from '../scm/ScmPanel'
import { DebugPanel } from '../debug/DebugPanel'
import { ExtensionsPanel } from '../extensions/ExtensionsPanel'

export type SidebarMode =
  | 'explorer'
  | 'search'
  | 'outline'
  | 'scm'
  | 'debug'
  | 'extensions'

export interface SidebarProps {
  mode: SidebarMode
  onModeChange: (mode: SidebarMode) => void
  onOpenFile?: (path: string, name?: string) => void
  onOpenSearchHit?: (hit: SearchHit) => void
  onSelectOutlineSymbol?: (sym: OutlineSymbol) => void
  branch?: string
}

export function Sidebar({
  mode,
  onModeChange,
  onOpenFile,
  onOpenSearchHit,
  onSelectOutlineSymbol,
  branch,
}: SidebarProps) {
  return (
    <div
      testId="sidebar-container"
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: '100%',
        height: '100%',
        backgroundColor: '#18181b',
        borderRightWidth: 1,
        borderColor: '#27272a',
        overflow: 'hidden',
      }}
    >
      {mode === 'explorer' && <FileTreeExplorer onOpenFile={onOpenFile} />}
      {mode === 'search' && <SearchPanel onOpenHit={onOpenSearchHit} />}
      {mode === 'outline' && <OutlinePanel onSelectSymbol={onSelectOutlineSymbol} />}
      {mode === 'scm' && <ScmPanel branch={branch} onOpenFile={onOpenFile} />}
      {mode === 'debug' && <DebugPanel />}
      {mode === 'extensions' && <ExtensionsPanel />}
    </div>
  )
}
