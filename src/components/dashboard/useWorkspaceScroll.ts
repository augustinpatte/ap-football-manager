import { type RefObject, useLayoutEffect, useRef } from "react";

/**
 * Remembers where the workspace was scrolled on a tab while a player's or team's profile is open
 * over it, and puts it back when the manager returns to that tab. The workspace is one scroller
 * that outlives the swap, so without this a profile opens part-way down and the list comes back
 * wherever the profile left it. Going to a different tab starts that tab at its top.
 */
export function useWorkspaceScroll(
  scroller: RefObject<HTMLElement | null>,
  tab: string,
  profileOpen: boolean,
): { onScroll: () => void } {
  const remembered = useRef({ tab, top: 0 });
  const wasOpen = useRef(false);

  useLayoutEffect(() => {
    const element = scroller.current;
    if (!element) return;
    if (profileOpen && !wasOpen.current) {
      element.scrollTop = 0;
    } else if (!profileOpen && wasOpen.current) {
      element.scrollTop = remembered.current.tab === tab ? remembered.current.top : 0;
    }
    wasOpen.current = profileOpen;
  }, [scroller, tab, profileOpen]);

  return {
    onScroll: () => {
      const element = scroller.current;
      if (element && !profileOpen) remembered.current = { tab, top: element.scrollTop };
    },
  };
}
