// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ComponentType } from 'react';
import { createBrowserRouter, type RouteObject } from 'react-router';
import type { Role } from '@/features/session';
import { AppShell } from '@/shell/app-shell';
import { AuthLayout } from '@/shell/auth-layout';
import { RequireRole } from '@/shell/guards';

type Load = () => Promise<{ Component: ComponentType }>;

// Each page is its own chunk, loaded when first visited: the first load only carries the shell.
const page = (path: string, load: Load): RouteObject => ({ path, lazy: load });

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

/** Every page of the portal, by address. */
export const routes: RouteObject[] = [
  // Public, signed in or not.
  page('/privacy', () => import('@/features/legal/pages/privacy').then((m) => ({ Component: m.PrivacyPage }))),
  page('/licenses', () => import('@/features/legal/pages/licenses').then((m) => ({ Component: m.LicensesPage }))),
  // The documentation lives at https://docs.romevi.net; vercel.json sends /docs/* to the same
  // path at its root (308).
  {
    element: <AuthLayout />,
    children: [
      page('/login', () => import('@/features/session/pages/login').then((m) => ({ Component: m.LoginPage }))),
      page('/register', () => import('@/features/session/pages/register').then((m) => ({ Component: m.RegisterPage }))),
      page('/forgot-password', () => import('@/features/session/pages/password').then((m) => ({ Component: m.ForgotPasswordPage }))),
      page('/reset-password', () => import('@/features/session/pages/password').then((m) => ({ Component: m.ResetPasswordPage }))),
      page('/verify-email', () => import('@/features/session/pages/verify-email').then((m) => ({ Component: m.VerifyEmailPage }))),
      page('/oauth/authorize', () => import('@/features/session/pages/oauth-authorize').then((m) => ({ Component: m.OAuthAuthorizePage }))),
    ],
  },
  {
    element: <AppShell />,
    children: [
      page('/', () => import('@/features/overview/pages/overview').then((m) => ({ Component: m.OverviewPage }))),
      page('/servers', () => import('@/features/servers/pages/servers').then((m) => ({ Component: m.ServersPage }))),
      page('/servers/:id', () => import('@/features/servers/pages/server').then((m) => ({ Component: m.ServerPage }))),
      page('/assets', () => import('@/features/assets/pages/assets').then((m) => ({ Component: m.AssetsPage }))),
      page('/assets/:id', () => import('@/features/assets/pages/asset').then((m) => ({ Component: m.AssetPage }))),
      page('/browse', () => import('@/features/browse/pages/browse').then((m) => ({ Component: m.BrowsePage }))),
      page('/browse/:id', () => import('@/features/browse/pages/server-page').then((m) => ({ Component: m.ServerPublicPage }))),
      page('/downloads', () => import('@/features/downloads/pages/downloads').then((m) => ({ Component: m.DownloadsPage }))),
      page('/subscription', () => import('@/features/plans/pages/subscription').then((m) => ({ Component: m.SubscriptionPage }))),
      page('/support', () => import('@/features/support/pages/support').then((m) => ({ Component: m.SupportPage }))),
      page('/support/:id', () => import('@/features/support/pages/ticket').then((m) => ({ Component: m.TicketPage }))),
      page('/profile', () => import('@/features/account/pages/profile-settings').then((m) => ({ Component: m.ProfileSettingsPage }))),
      page('/u/:key', () => import('@/features/profiles/pages/profile').then((m) => ({ Component: m.ProfilePage }))),
      page('/account', () => import('@/features/account/pages/account').then((m) => ({ Component: m.AccountPage }))),
      staff('/staff/tickets', 'support', () => import('@/features/support/pages/staff-tickets').then((m) => ({ Component: m.StaffTicketsPage }))),
      staff('/staff/reports', 'support', () => import('@/features/reports/pages/staff-reports').then((m) => ({ Component: m.StaffReportsPage }))),
      staff('/admin/users', 'admin', () => import('@/features/admin/pages/admin-users').then((m) => ({ Component: m.AdminUsersPage }))),
      page('*', () => import('@/shell/not-found').then((m) => ({ Component: m.NotFoundPage }))),
    ],
  },
];

export const router = createBrowserRouter(routes);
