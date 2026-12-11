import { createBrowserRouter, type RouteObject } from 'react-router';
import { AppShell } from './layouts/app-shell';
import { AuthLayout } from './layouts/auth-layout';

// Each page is its own chunk, loaded when first visited: the first load only carries the shell.
const page = (path: string, load: () => Promise<{ Component: React.ComponentType }>): RouteObject => ({ path, lazy: load });

export const router = createBrowserRouter([
  {
    element: <AuthLayout />,
    children: [
      page('/login', () => import('./pages/login').then((m) => ({ Component: m.LoginPage }))),
      page('/register', () => import('./pages/register').then((m) => ({ Component: m.RegisterPage }))),
      page('/forgot-password', () => import('./pages/password').then((m) => ({ Component: m.ForgotPasswordPage }))),
      page('/reset-password', () => import('./pages/password').then((m) => ({ Component: m.ResetPasswordPage }))),
      page('/verify-email', () => import('./pages/verify-email').then((m) => ({ Component: m.VerifyEmailPage }))),
      page('/launcher/authorize', () => import('./pages/launcher-authorize').then((m) => ({ Component: m.LauncherAuthorizePage }))),
      page('/signup/complete', () => import('./pages/signup-complete').then((m) => ({ Component: m.SignupCompletePage }))),
    ],
  },
  {
    element: <AppShell />,
    children: [
      page('/', () => import('./pages/overview').then((m) => ({ Component: m.OverviewPage }))),
      page('/servers', () => import('./pages/servers').then((m) => ({ Component: m.ServersPage }))),
      page('/servers/:id', () => import('./pages/server').then((m) => ({ Component: m.ServerPage }))),
      page('/assets', () => import('./pages/assets').then((m) => ({ Component: m.AssetsPage }))),
      page('/assets/:id', () => import('./pages/asset').then((m) => ({ Component: m.AssetPage }))),
      page('/browse', () => import('./pages/browse').then((m) => ({ Component: m.BrowsePage }))),
      page('/downloads', () => import('./pages/downloads').then((m) => ({ Component: m.DownloadsPage }))),
      page('/subscription', () => import('./pages/subscription').then((m) => ({ Component: m.SubscriptionPage }))),
      page('/support', () => import('./pages/support').then((m) => ({ Component: m.SupportPage }))),
      page('/support/:id', () => import('./pages/ticket').then((m) => ({ Component: m.TicketPage }))),
      page('/account', () => import('./pages/account').then((m) => ({ Component: m.AccountPage }))),
      page('/staff/tickets', () => import('./pages/staff-tickets').then((m) => ({ Component: m.StaffTicketsPage }))),
      page('/admin/users', () => import('./pages/admin-users').then((m) => ({ Component: m.AdminUsersPage }))),
      page('*', () => import('./pages/not-found').then((m) => ({ Component: m.NotFoundPage }))),
    ],
  },
]);
