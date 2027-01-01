import { describe, expect, it, vi } from 'vitest';
import { createTargetPaste, pastedTarget } from './pasteTarget';

describe('pastedTarget', () => {
  it.each([
    ['C:\\dev\\app', 'C:\\dev\\app'],
    ['  C:\\dev\\app\r\n', 'C:\\dev\\app'],
    ['"C:\\dev\\Mein Projekt"', 'C:\\dev\\Mein Projekt'],
    ['/c/dev/app\n', 'C:\\dev\\app'],
    ['file:///C:/dev/app', 'C:\\dev\\app'],
    ['https://github.com/acme/app', 'https://github.com/acme/app'],
    ['git@github.com:acme/app.git\n', 'git@github.com:acme/app.git'],
    ['acme/app', 'acme/app'],
  ])('takes %j', (text, target) => expect(pastedTarget(text)).toBe(target));

  it.each([
    '',
    '  ',
    'app',
    'npm run dev',
    '/home/demo/app',
    'C:\\dev\\a\r\nC:\\dev\\b',
  ])('leaves %j alone', (text) => expect(pastedTarget(text)).toBeNull());
});

function paste(text: string, extra: Partial<ClipboardEvent> = {}) {
  return {
    defaultPrevented: false,
    target: null,
    clipboardData: { getData: () => text },
    ...extra,
    preventDefault: vi.fn(),
  } as unknown as ClipboardEvent;
}
const input = (value = '') => ({
  value,
  setRangeText: vi.fn(),
  dispatchEvent: vi.fn(),
});

describe('createTargetPaste', () => {
  it('replaces the whole field text with one input event', () => {
    const field = input('C:\\old');
    const event = paste('C:\\dev\\app');
    createTargetPaste({ blocked: () => false, field: () => field as never })(
      event,
    );
    expect(event.preventDefault).toHaveBeenCalledOnce();
    expect(field.setRangeText).toHaveBeenCalledExactlyOnceWith(
      'C:\\dev\\app',
      0,
      6,
      'end',
    );
    expect(field.dispatchEvent).toHaveBeenCalledOnce();
  });

  it('never opens the field for other text, a text field, a dialog or a handled paste', () => {
    const field = vi.fn(() => input() as never);
    const handle = createTargetPaste({ blocked: () => false, field });
    const events = [
      paste('npm run dev'),
      paste('C:\\dev\\app', { target: { tagName: 'TEXTAREA' } as never }),
      paste('C:\\dev\\app', { defaultPrevented: true }),
    ];
    events.forEach(handle);
    const inDialog = paste('C:\\dev\\app');
    createTargetPaste({ blocked: () => true, field })(inDialog);
    expect(field).not.toHaveBeenCalled();
    for (const event of [...events, inDialog])
      expect(event.preventDefault).not.toHaveBeenCalled();
  });

  it('leaves the paste alone while the field is not there yet', () => {
    const event = paste('C:\\dev\\app');
    createTargetPaste({ blocked: () => false, field: () => null })(event);
    expect(event.preventDefault).not.toHaveBeenCalled();
  });
});
