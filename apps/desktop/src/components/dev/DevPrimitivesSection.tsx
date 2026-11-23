import React, { useState } from 'react';
import { Search, Folder, MessageSquare, Plus } from 'lucide-react';
import {
  Button, IconButton, Input, SearchField, SegmentedControl, Chip, Card,
  Kbd, Switch, Progress, ProgressRing, Tooltip, EmptyState, Skeleton,
  Dialog, Toast, Popover, ListRow, Sheet
} from '../ui';

export const DevPrimitivesSection: React.FC = () => {
  const queryParams = new URLSearchParams(typeof window !== 'undefined' ? window.location.search : '');
  const initialOverlay = queryParams.get('overlay');
  const [segValue, setSegValue] = useState('all');
  const [switchVal, setSwitchVal] = useState(false);
  const [dialogOpen, setDialogOpen] = useState(initialOverlay === 'dialog');
  const [sheetOpen, setSheetOpen] = useState(initialOverlay === 'sheet');
  const [toastOpen, setToastOpen] = useState(initialOverlay === 'toast');
  const [popoverOpen, setPopoverOpen] = useState(initialOverlay === 'popover');
  const [inputValue, setInputValue] = useState('');

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '24px' }}>
      <Card title="Buttons & IconButtons">
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: '10px', alignItems: 'center' }}>
          <Button variant="primary">Primary</Button>
          <Button variant="secondary">Secondary</Button>
          <Button variant="destructive-ghost">Destructive</Button>
          <Button variant="secondary" disabled>Disabled</Button>
          <IconButton icon={<Plus size={16} />} aria-label="Add" variant="secondary" />
          <IconButton icon={<Search size={16} />} aria-label="Search" variant="ghost" />
        </div>
      </Card>

      <Card title="Inputs & SearchFields">
        <div style={{ display: 'flex', flexDirection: 'column', gap: '12px', maxWidth: '400px' }}>
          <SearchField value={inputValue} onChange={(e) => setInputValue(e.target.value)} placeholder="Search your files..." />
          <Input placeholder="Standard text input..." />
          <Input placeholder="Error state..." error="Directory not accessible" />
        </div>
      </Card>

      <Card title="SegmentedControl & Chips">
        <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
          <SegmentedControl
            options={[
              { value: 'all', label: 'All files' },
              { value: 'docs', label: 'Documents' },
              { value: 'media', label: 'Media' },
            ]}
            value={segValue}
            onChange={setSegValue}
          />
          <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap', alignItems: 'center' }}>
            <Chip variant="selected">All files</Chip>
            <Chip>PDF Documents</Chip>
            <Chip variant="warning">With issues</Chip>
            <Kbd>Ctrl</Kbd> + <Kbd>K</Kbd>
          </div>
        </div>
      </Card>

      <Card title="Progress & Rings">
        <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
          <Progress value={49} height={4} />
          <div style={{ display: 'flex', gap: '16px', alignItems: 'center' }}>
            <ProgressRing value={49} size={24} />
            <ProgressRing value={100} size={24} color="var(--color-success)" />
            <ProgressRing value={32} size={24} isPaused />
            <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
              <Switch checked={switchVal} onChange={setSwitchVal} aria-label="Keep up to date" />
              <span style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>Keep up to date</span>
            </div>
          </div>
        </div>
      </Card>

      <Card title="ListRows & Skeletons">
        <div style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
          <ListRow
            leftIcon={<Folder size={16} />}
            title="financial_report_2026.pdf"
            subtitle="/Users/founder/Documents/Legal/financial_report_2026.pdf"
            rightContent={<span className="tabular">2.4 MB</span>}
            onClick={() => {}}
          />
          <ListRow
            leftIcon={<MessageSquare size={16} />}
            title="Selected row state"
            subtitle="Grounded excerpt highlight"
            isSelected
            rightContent={<span style={{ color: 'var(--color-accent)' }}>Active</span>}
          />
          <Skeleton height={36} />
        </div>
      </Card>

      <Card title="Interactive Overlays (Dialog, Sheet, Popover, Toast, Tooltip)">
        <div style={{ display: 'flex', gap: '10px', flexWrap: 'wrap', alignItems: 'center' }}>
          <Button variant="secondary" onClick={() => setDialogOpen(true)}>Open Dialog</Button>
          <Button variant="secondary" onClick={() => setSheetOpen(true)}>Open Sheet</Button>
          <Button variant="secondary" onClick={() => setToastOpen(true)}>Trigger Toast</Button>
          <Popover
            isOpen={popoverOpen}
            onClose={() => setPopoverOpen(false)}
            trigger={<Button variant="secondary" onClick={() => setPopoverOpen(!popoverOpen)}>Toggle Popover</Button>}
          >
            <div style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
              Popover overlay surface content.
            </div>
          </Popover>
          <Tooltip content="Tooltip helper text" position="top">
            <Button variant="secondary">Hover for Tooltip</Button>
          </Tooltip>
        </div>
      </Card>

      <EmptyState
        icon={<Folder size={32} />}
        title="Empty state example"
        description="Connect a directory to begin indexing your private documents."
        action={<Button variant="primary">Add folder</Button>}
      />

      <Dialog
        isOpen={dialogOpen}
        onClose={() => setDialogOpen(false)}
        title="Sample Dialog"
        description="This is an isolated dialog verification test."
        confirmLabel="Confirm"
        onConfirm={() => setDialogOpen(false)}
      />

      <Sheet
        isOpen={sheetOpen}
        onClose={() => setSheetOpen(false)}
        title="Sample Sheet"
        description="Slide-over inspector panel test."
      >
        <div style={{ color: 'var(--color-secondary)', fontSize: 'var(--text-sm)' }}>
          Detailed sheet inspection view content.
        </div>
      </Sheet>

      {toastOpen && (
        <Toast
          message="Operation completed successfully."
          onDismiss={() => setToastOpen(false)}
          durationMs={2000}
        />
      )}
    </div>
  );
};
