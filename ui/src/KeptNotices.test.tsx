import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import type { Notices } from './engine';
import { KeptNotices } from './VersionFlag';

const only = (part: Partial<Notices>): Notices => ({
  asked_next: [],
  reopen: [],
  kept: [],
  ...part,
});

describe('KeptNotices', () => {
  it('shows nothing when there is nothing to say', () => {
    const { container } = render(<KeptNotices notices={only({})} />);
    expect(container).toBeEmptyDOMElement();
  });

  it('says when a missed choice will be asked, and where once it is', () => {
    const notices = only({ asked_next: ['Level 2, Feat: choose 1 skill'] });
    const { rerender } = render(<KeptNotices notices={notices} />);
    const box = screen.getByRole('region', { name: 'Still to choose' });
    expect(box).toHaveTextContent('Level 2, Feat: choose 1 skill');
    expect(box).toHaveTextContent("You'll be asked at your next level-up");
    expect(box).not.toHaveTextContent('Edit character');
    rerender(<KeptNotices notices={notices} leveling />);
    expect(box).toHaveTextContent('Unfinished from earlier levels step');
    expect(box).not.toHaveTextContent('next level-up');
  });

  it('sends a choice no level-up asks for to Edit character', () => {
    render(<KeptNotices notices={only({ reopen: ['Level 2, Feat: choose 1 skill'] })} />);
    const box = screen.getByRole('region', { name: 'Still to choose' });
    expect(box).toHaveTextContent('use Edit character on the sheet and reopen that level');
    expect(box).not.toHaveTextContent('next level-up');
  });

  it('keeps older picks apart from choices to make', () => {
    render(<KeptNotices notices={only({ kept: ['Level 3, Feat: not allowed'] })} />);
    expect(screen.getByRole('region', { name: 'Kept from older rules' })).toHaveTextContent(
      "You don't need to do anything",
    );
    expect(screen.queryByRole('region', { name: 'Still to choose' })).toBeNull();
  });
});
