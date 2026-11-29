import React from 'react'
import { Button } from '@gpuix/react'
import { Icon, type IconName } from '../ui/Icon'
import type { SidebarMode } from './Sidebar'

export interface ActivityBarProps {
  activeMode: SidebarMode | null
  onToggleMode: (mode: SidebarMode) => void
  onOpenSettings?: () => void
}

interface ActivityItem {
  id: SidebarMode
  title: string
  icon: IconName
}

const ITEMS: ActivityItem[] = [
  { id: 'explorer', title: 'Explorer', icon: 'folder' },
  { id: 'search', title: 'Search', icon: 'search' },
  { id: 'outline', title: 'Outline', icon: 'list' },
  { id: 'scm', title: 'Source Control', icon: 'gitBranch' },
  { id: 'debug', title: 'Run and Debug', icon: 'zap' },
  { id: 'extensions', title: 'Extensions', icon: 'blocks' },
]

export function ActivityBar({
  activeMode,
  onToggleMode,
  onOpenSettings,
}: ActivityBarProps) {
  return (
    <div
      testId="activity-bar"
      style={{
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'space-between',
        width: 48,
        height: '100%',
        backgroundColor: '#141416',
        borderRightWidth: 1,
        borderColor: '#27272a',
        paddingTop: 8,
        paddingBottom: 8,
        flexShrink: 0,
        userSelect: 'none',
      }}
    >
      {/* Top action icons */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          gap: 6,
          width: '100%',
        }}
      >
        {ITEMS.map((item) => {
          const isActive = activeMode === item.id
          return (
            <Button
              key={item.id}
              testId={`activity-bar-btn-${item.id}`}
              onClick={() => onToggleMode(item.id)}
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                width: 40,
                height: 40,
                borderRadius: 6,
                backgroundColor: isActive ? '#27272a' : 'transparent',
                borderLeftWidth: isActive ? 2 : 0,
                borderColor: '#e2795b',
                cursor: 'pointer',
                hover: { backgroundColor: '#222226' },
              }}
            >
              <Icon
                name={item.icon}
                size={18}
                color={isActive ? '#f4f4f5' : '#71717a'}
              />
            </Button>
          )
        })}
      </div>

      {/* Bottom settings icon */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          gap: 6,
          width: '100%',
        }}
      >
        <Button
          testId="activity-bar-settings-btn"
          onClick={() => onOpenSettings?.()}
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            width: 40,
            height: 40,
            borderRadius: 6,
            backgroundColor: 'transparent',
            cursor: 'pointer',
            hover: { backgroundColor: '#222226' },
          }}
        >
          <Icon name="settings" size={18} color="#71717a" />
        </Button>
      </div>
    </div>
  )
}
