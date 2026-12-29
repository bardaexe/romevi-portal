// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ComponentType } from 'react';
import { createBrowserRouter, redirect, type RouteObject } from 'react-router';
import type { Role } from '@/features/session';
import { AppShell, OPEN } from '@/shell/app-shell';
import { AuthLayout } from '@/shell/auth-layout';
import { RequireDeveloper, RequireReviewer, RequireRole } from '@/shell/guards';

type Load = () => Promise<{ Component: ComponentType }>;

// Each page is its own chunk, loaded when first visited: the first load only carries the shell.
const page = (path: string, load: Load): RouteObject => ({ path, lazy: load });

/** A page everyone can open, signed in or not: the shell reads the mark (`OPEN`). */
const open = (path: string, load: Load): RouteObject => ({ ...page(path, load), handle: OPEN });

/** A staff page: only people with the role (or admins) see it; everyone else is told so. */
const staff = (path: string, role: Exclude<Role, 'developer'>, load: Load): RouteObject =>
  page(path, () =>
    load().then(({ Component }) => ({
      Component: () => (
        <RequireRole role={role}>
          <Component />
        </RequireRole>
      ),
    })),
  );

/** A page about bans that reviewers see too, not only admins. */
const reviewer = (path: string, load: Load): RouteObject =>
  page(path, () =>
    load().then(({ Component }) => ({
      Component: () => (
        <RequireReviewer>
          <Component />
        </RequireReviewer>
      ),
    })),
  );

/** A developers-only page (hosted assets, for now): anyone else gets the not-found page. */
const developer = (path: string, load: Load): RouteObject =>
  page(path, () =>
    load().then(({ Component }) => ({
      Component: () => (
        <RequireDeveloper>
          <Component />
        </RequireDeveloper>
      ),
    })),
  );

/** Every page of the portal, by address. */
export const routes: RouteObject[] = [
  // Public, signed in or not.
  page('/privacy', () => import('@/features/legal/pages/privacy').then((routeModule) => ({ Component: routeModule.PrivacyPage }))),
  page('/licenses', () => import('@/features/legal/pages/licenses').then((routeModule) => ({ Component: routeModule.LicensesPage }))),
  // The subscription page is gone (everything is free): old bookmarks land on the overview.
  { path: '/subscription', loader: () => redirect('/') },
  // The documentation lives at https://docs.romevi.net; vercel.json sends /docs/* to the same
  // path at its root (308).
  {
    element: <AuthLayout />,
    children: [
      page('/login', () => import('@/features/session/pages/login').then((routeModule) => ({ Component: routeModule.LoginPage }))),
      page('/register', () => import('@/features/session/pages/register').then((routeModule) => ({ Component: routeModule.RegisterPage }))),
      page('/forgot-password', () => import('@/features/session/pages/password').then((routeModule) => ({ Component: routeModule.ForgotPasswordPage }))),
      page('/reset-password', () => import('@/features/session/pages/password').then((routeModule) => ({ Component: routeModule.ResetPasswordPage }))),
      page('/verify-email', () => import('@/features/session/pages/verify-email').then((routeModule) => ({ Component: routeModule.VerifyEmailPage }))),
      page('/oauth/authorize', () => import('@/features/session/pages/oauth-authorize').then((routeModule) => ({ Component: routeModule.OAuthAuthorizePage }))),
    ],
  },
  {
    element: <AppShell />,
    children: [
      page('/', () => import('@/features/overview/pages/overview').then((routeModule) => ({ Component: routeModule.OverviewPage }))),
      page('/servers', () => import('@/features/servers/pages/servers').then((routeModule) => ({ Component: routeModule.ServersPage }))),
      page('/servers/:id', () => import('@/features/servers/pages/server').then((routeModule) => ({ Component: routeModule.ServerPage }))),
      page('/servers/:id/panel', () => import('@/features/panel/pages/panel').then((routeModule) => ({ Component: routeModule.PanelPage }))),
      developer('/assets', () => import('@/features/assets/pages/assets').then((routeModule) => ({ Component: routeModule.AssetsPage }))),
      developer('/assets/:id', () => import('@/features/assets/pages/asset').then((routeModule) => ({ Component: routeModule.AssetPage }))),
      open('/browse', () => import('@/features/browse/pages/browse').then((routeModule) => ({ Component: routeModule.BrowsePage }))),
      open('/browse/:id', () => import('@/features/browse/pages/server-page').then((routeModule) => ({ Component: routeModule.ServerPublicPage }))),
      open('/downloads', () => import('@/features/downloads/pages/downloads').then((routeModule) => ({ Component: routeModule.DownloadsPage }))),
      page('/support', () => import('@/features/support/pages/support').then((routeModule) => ({ Component: routeModule.SupportPage }))),
      page('/support/:id', () => import('@/features/support/pages/ticket').then((routeModule) => ({ Component: routeModule.TicketPage }))),
      page('/profile', () => import('@/features/account/pages/profile-settings').then((routeModule) => ({ Component: routeModule.ProfileSettingsPage }))),
      page('/u/:key', () => import('@/features/profiles/pages/profile').then((routeModule) => ({ Component: routeModule.ProfilePage }))),
      page('/account', () => import('@/features/account/pages/account').then((routeModule) => ({ Component: routeModule.AccountPage }))),
      // Linked from the message that refuses a banned player, and from the account page while there is something.
      page('/bans', () => import('@/features/bans/pages/bans').then((routeModule) => ({ Component: routeModule.BansPage }))),
      // Linked from the launcher's window of a server's mods and from the terms.
      page('/report-mod', () => import('@/features/mods/pages/report-mod').then((routeModule) => ({ Component: routeModule.ReportModPage }))),
      staff('/staff/tickets', 'support', () => import('@/features/support/pages/staff-tickets').then((routeModule) => ({ Component: routeModule.StaffTicketsPage }))),
      staff('/staff/reports', 'support', () => import('@/features/reports/pages/staff-reports').then((routeModule) => ({ Component: routeModule.StaffReportsPage }))),
      staff('/staff/mods', 'support', () => import('@/features/mods/pages/staff-mods').then((routeModule) => ({ Component: routeModule.StaffModsPage }))),
      staff('/admin/users', 'admin', () => import('@/features/admin/pages/admin-users').then((routeModule) => ({ Component: routeModule.AdminUsersPage }))),
      reviewer('/staff/bans', () => import('@/features/bans/pages/staff-cases').then((routeModule) => ({ Component: routeModule.StaffCasesPage }))),
      reviewer('/staff/bans/cases/:id', () => import('@/features/bans/pages/staff-case').then((routeModule) => ({ Component: routeModule.StaffCasePage }))),
      reviewer('/staff/bans/bans/:id', () => import('@/features/bans/pages/staff-ban').then((routeModule) => ({ Component: routeModule.StaffBanPage }))),
      reviewer('/staff/bans/appeals', () => import('@/features/bans/pages/staff-appeals').then((routeModule) => ({ Component: routeModule.StaffAppealsPage }))),
      staff('/staff/bans/waves', 'admin', () => import('@/features/bans/pages/staff-waves').then((routeModule) => ({ Component: routeModule.StaffWavesPage }))),
      staff('/staff/bans/reviewers', 'admin', () => import('@/features/bans/pages/staff-reviewers').then((routeModule) => ({ Component: routeModule.StaffReviewersPage }))),
      staff('/staff/bans/record', 'admin', () => import('@/features/bans/pages/staff-record').then((routeModule) => ({ Component: routeModule.StaffRecordPage }))),
      staff('/admin/users/:id/stored', 'admin', () => import('@/features/admin/pages/admin-stored').then((routeModule) => ({ Component: routeModule.AdminStoredPage }))),
      staff('/admin/anti-cheat', 'admin', () => import('@/features/admin/pages/admin-anti-cheat').then((routeModule) => ({ Component: routeModule.AdminAntiCheatPage }))),
      open('*', () => import('@/shell/not-found').then((routeModule) => ({ Component: routeModule.NotFoundPage }))),
    ],
  },
];

export const router = createBrowserRouter(routes);
