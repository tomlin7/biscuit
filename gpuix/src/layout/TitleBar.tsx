import React, { useState } from 'react'
import { Button, useGpuix } from '@gpuix/react'
import { Icon } from '../ui/Icon'
import {
  handleTitlebarMouseDown,
  isWindowMaximized,
  toggleWindowZoom,
  endWindowDrag,
} from '../window-drag'
import type { SidebarMode } from './Sidebar'

export interface TitleBarProps {
  sidebarOpen: boolean
  sidebarMode: SidebarMode
  onToggleSidebarMode: (mode: SidebarMode) => void
  rootName?: string
  activePath?: string
  onOpenFolder?: () => void
  onQuickOpen?: () => void
  onCommandPalette?: () => void
  onOpenSettings?: () => void
  onRunActiveFile?: () => void
  aiOpen?: boolean
  onToggleAi?: () => void
}

export function TitleBar({
  sidebarOpen,
  sidebarMode,
  onToggleSidebarMode,
  rootName = 'Morsel',
  activePath,
  onOpenFolder,
  onQuickOpen,
  onCommandPalette,
  onOpenSettings,
  onRunActiveFile,
  aiOpen = false,
  onToggleAi,
}: TitleBarProps) {
  const { renderer } = useGpuix()
  const isDarwin = typeof process !== 'undefined' && process.platform === 'darwin'
  const [maximized, setMaximized] = useState(false)

  const handleModeClick = (mode: SidebarMode) => {
    onToggleSidebarMode(mode)
  }

  const handleMinimize = (e: any) => {
    e?.stopPropagation?.()
    const r = renderer as any
    if (r) {
      if (typeof r.minimizeWindow === 'function') {
        r.minimizeWindow()
      } else if (typeof r.minimize === 'function') {
        r.minimize()
      }
    }
  }

  const handleToggleMaximize = (e: any) => {
    e?.stopPropagation?.()
    if (renderer) {
      toggleWindowZoom(renderer)
      setMaximized(isWindowMaximized())
    }
  }

  const handleClose = (e: any) => {
    e?.stopPropagation?.()
    const r = renderer as any
    if (r) {
      if (typeof r.closeWindow === 'function') {
        r.closeWindow()
      } else if (typeof r.close === 'function') {
        r.close()
      } else if (typeof process !== 'undefined' && process.exit) {
        process.exit(0)
      }
    }
  }

  return (
    <div
      testId="header-titlebar"
      onMouseDown={(e) => handleTitlebarMouseDown(e, renderer)}
      onMouseUp={() => endWindowDrag()}
      style={{
        display: 'flex',
        flexDirection: 'row',
        alignItems: 'center',
        justifyContent: 'space-between',
        height: 38,
        width: '100%',
        backgroundColor: '#161618',
        borderBottomWidth: 1,
        borderColor: '#27272a',
        paddingLeft: isDarwin ? 80 : 10,
        paddingRight: 10,
        userSelect: 'none',
        flexShrink: 0,
      }}
    >
      {/* Left Navigation Buttons: Activity Modes */}
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2 }}>
        <Button
          testId="titlebar-mode-explorer"
          onClick={(e: any) => {
            e?.stopPropagation?.()
            handleModeClick('explorer')
          }}
          style={{
            padding: 6,
            borderRadius: 4,
            backgroundColor: sidebarOpen && sidebarMode === 'explorer' ? '#27272a' : 'transparent',
            cursor: 'pointer',
            hover: { backgroundColor: '#222226' },
          }}
        >
          <Icon
            name="folder"
            size={14}
            color={sidebarOpen && sidebarMode === 'explorer' ? '#e2795b' : '#a1a1aa'}
          />
        </Button>

        <Button
          testId="titlebar-mode-search"
          onClick={(e: any) => {
            e?.stopPropagation?.()
            handleModeClick('search')
          }}
          style={{
            padding: 6,
            borderRadius: 4,
            backgroundColor: sidebarOpen && sidebarMode === 'search' ? '#27272a' : 'transparent',
            cursor: 'pointer',
            hover: { backgroundColor: '#222226' },
          }}
        >
          <Icon
            name="search"
            size={14}
            color={sidebarOpen && sidebarMode === 'search' ? '#e2795b' : '#a1a1aa'}
          />
        </Button>

        <Button
          testId="titlebar-mode-outline"
          onClick={(e: any) => {
            e?.stopPropagation?.()
            handleModeClick('outline')
          }}
          style={{
            padding: 6,
            borderRadius: 4,
            backgroundColor: sidebarOpen && sidebarMode === 'outline' ? '#27272a' : 'transparent',
            cursor: 'pointer',
            hover: { backgroundColor: '#222226' },
          }}
        >
          <Icon
            name="list"
            size={14}
            color={sidebarOpen && sidebarMode === 'outline' ? '#e2795b' : '#a1a1aa'}
          />
        </Button>

        <Button
          testId="titlebar-mode-scm"
          onClick={(e: any) => {
            e?.stopPropagation?.()
            handleModeClick('scm')
          }}
          style={{
            padding: 6,
            borderRadius: 4,
            backgroundColor: sidebarOpen && sidebarMode === 'scm' ? '#27272a' : 'transparent',
            cursor: 'pointer',
            hover: { backgroundColor: '#222226' },
          }}
        >
          <Icon
            name="gitBranch"
            size={14}
            color={sidebarOpen && sidebarMode === 'scm' ? '#e2795b' : '#a1a1aa'}
          />
        </Button>

        <Button
          testId="titlebar-mode-debug"
          onClick={(e: any) => {
            e?.stopPropagation?.()
            handleModeClick('debug')
          }}
          style={{
            padding: 6,
            borderRadius: 4,
            backgroundColor: sidebarOpen && sidebarMode === 'debug' ? '#27272a' : 'transparent',
            cursor: 'pointer',
            hover: { backgroundColor: '#222226' },
          }}
        >
          <Icon
            name="zap"
            size={14}
            color={sidebarOpen && sidebarMode === 'debug' ? '#e2795b' : '#a1a1aa'}
          />
        </Button>

        <Button
          testId="titlebar-mode-extensions"
          onClick={(e: any) => {
            e?.stopPropagation?.()
            handleModeClick('extensions')
          }}
          style={{
            padding: 6,
            borderRadius: 4,
            backgroundColor: sidebarOpen && sidebarMode === 'extensions' ? '#27272a' : 'transparent',
            cursor: 'pointer',
            hover: { backgroundColor: '#222226' },
          }}
        >
          <Icon
            name="blocks"
            size={14}
            color={sidebarOpen && sidebarMode === 'extensions' ? '#e2795b' : '#a1a1aa'}
          />
        </Button>
      </div>

      {/* Center: Project Pill & Quick Open triggers */}
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
        {/* Project Name button */}
        <Button
          testId="titlebar-project-btn"
          onClick={(e: any) => {
            e?.stopPropagation?.()
            onOpenFolder?.()
          }}
          style={{
            display: 'flex',
            flexDirection: 'row',
            alignItems: 'center',
            gap: 6,
            height: 24,
            paddingLeft: 8,
            paddingRight: 8,
            borderRadius: 4,
            backgroundColor: '#1f1f23',
            cursor: 'pointer',
            hover: { backgroundColor: '#27272a' },
          }}
        >
          <Icon name="folder" size={12} color="#e2795b" />
          <text style={{ fontSize: 11, fontWeight: 'bold', color: '#f4f4f5' }}>
            {rootName}
          </text>
          <Icon name="plus" size={10} color="#71717a" />
        </Button>

        {/* Quick Open search pill */}
        {onQuickOpen && (
          <Button
            testId="titlebar-quick-open-btn"
            onClick={(e: any) => {
              e?.stopPropagation?.()
              onQuickOpen()
            }}
            style={{
              display: 'flex',
              flexDirection: 'row',
              alignItems: 'center',
              gap: 6,
              height: 24,
              paddingLeft: 10,
              paddingRight: 10,
              borderRadius: 4,
              backgroundColor: '#1f1f23',
              borderWidth: 1,
              borderColor: '#2f2f35',
              cursor: 'pointer',
              hover: { backgroundColor: '#27272a' },
            }}
          >
            <Icon name="search" size={12} color="#71717a" />
            <text style={{ fontSize: 11, color: '#a1a1aa' }}>
              Search files (Ctrl+P)
            </text>
          </Button>
        )}

        {/* Command Palette pill */}
        {onCommandPalette && (
          <Button
            testId="titlebar-command-palette-btn"
            onClick={(e: any) => {
              e?.stopPropagation?.()
              onCommandPalette()
            }}
            style={{
              display: 'flex',
              flexDirection: 'row',
              alignItems: 'center',
              gap: 6,
              height: 24,
              paddingLeft: 8,
              paddingRight: 8,
              borderRadius: 4,
              backgroundColor: '#1f1f23',
              borderWidth: 1,
              borderColor: '#2f2f35',
              cursor: 'pointer',
              hover: { backgroundColor: '#27272a' },
            }}
          >
            <text style={{ fontSize: 11, color: '#a1a1aa' }}>
              Commands (Ctrl+Shift+P)
            </text>
          </Button>
        )}
      </div>

      {/* Right Actions: Run file, Toggle AI, Settings, Window Controls */}
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
        {onRunActiveFile && (
          <Button
            testId="titlebar-run-file-btn"
            onClick={(e: any) => {
              e?.stopPropagation?.()
              onRunActiveFile()
            }}
            disabled={!activePath}
            style={{
              padding: 6,
              borderRadius: 4,
              backgroundColor: 'transparent',
              cursor: activePath ? 'pointer' : 'default',
              hover: { backgroundColor: '#222226' },
            }}
          >
            <Icon name="play" size={14} color={activePath ? '#10b981' : '#52525b'} />
          </Button>
        )}

        {onToggleAi && (
          <Button
            testId="titlebar-ai-btn"
            onClick={(e: any) => {
              e?.stopPropagation?.()
              onToggleAi()
            }}
            style={{
              padding: 6,
              borderRadius: 4,
              backgroundColor: aiOpen ? '#e2795b33' : 'transparent',
              cursor: 'pointer',
              hover: { backgroundColor: '#222226' },
            }}
          >
            <Icon name="sparkle" size={14} color={aiOpen ? '#e2795b' : '#a1a1aa'} />
          </Button>
        )}

        {onOpenSettings && (
          <Button
            testId="titlebar-settings-btn"
            onClick={(e: any) => {
              e?.stopPropagation?.()
              onOpenSettings()
            }}
            style={{
              padding: 6,
              borderRadius: 4,
              backgroundColor: 'transparent',
              cursor: 'pointer',
              hover: { backgroundColor: '#222226' },
            }}
          >
            <Icon name="settings" size={14} color="#a1a1aa" />
          </Button>
        )}

        {/* Windows / Linux Window Controls */}
        {!isDarwin && typeof document === 'undefined' && (
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2, marginLeft: 4 }}>
            <Button
              testId="window-minimize"
              onClick={handleMinimize}
              style={{
                width: 28,
                height: 24,
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                backgroundColor: 'transparent',
                cursor: 'pointer',
                hover: { backgroundColor: '#27272a' },
              }}
            >
              <Icon name="minimize" size={11} color="#a1a1aa" />
            </Button>

            <Button
              testId="window-maximize"
              onClick={handleToggleMaximize}
              style={{
                width: 28,
                height: 24,
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                backgroundColor: 'transparent',
                cursor: 'pointer',
                hover: { backgroundColor: '#27272a' },
              }}
            >
              <Icon name={maximized ? 'restore' : 'maximize'} size={11} color="#a1a1aa" />
            </Button>

            <Button
              testId="window-close"
              onClick={handleClose}
              style={{
                width: 28,
                height: 24,
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                backgroundColor: 'transparent',
                cursor: 'pointer',
                hover: { backgroundColor: '#ef4444' },
              }}
            >
              <Icon name="close" size={11} color="#a1a1aa" />
            </Button>
          </div>
        )}
      </div>
    </div>
  )
}
