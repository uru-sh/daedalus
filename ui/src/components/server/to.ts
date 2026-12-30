import type { NavigateOptions } from '@tanstack/react-router'

/** One page of a module. */
export const page = (category: string, tab: string): NavigateOptions => ({
  to: '/c/$category',
  params: { category },
  search: { tab },
})
/** One of the home computer's own pages. */
export const ofHome = (name: string): NavigateOptions => ({
  to: '/computers/home/$page',
  params: { page: name },
})
