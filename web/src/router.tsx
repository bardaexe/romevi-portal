import { createBrowserRouter, type RouteObject } from 'react-router';
import { AppShell } from './layouts/app-shell';
import { AuthLayout } from './layouts/auth-layout';

// Each page is its own chunk, loaded when first visited: the first load only carries the shell.
const page = (path: string, load: () => Promise<{ Component: React.ComponentType }>): RouteObject => ({ path, lazy: load });

export const router = createBrowserRouter([
  // Public, signed in or not.
  page('/privacy', () => import('./pages/privacy').then((m) => ({ Component: m.PrivacyPage }))),
  // The documentation, public too, in its own frame.
  {
    path: '/docs',
    lazy: () => import('./docs/layout').then((m) => ({ Component: m.DocsLayout })),
    children: [
      { index: true, lazy: () => import('./docs/pages/guide').then((m) => ({ Component: m.GuidePage })) },
      page('reference', () => import('./docs/pages/reference').then((m) => ({ Component: m.ReferenceHome }))),
      page('reference/:kind', () => import('./docs/pages/reference').then((m) => ({ Component: m.ReferenceKind }))),
      page('reference/class/:name', () => import('./docs/pages/reference').then((m) => ({ Component: m.ClassPageRoute }))),
      page('reference/:kind/:name', () => import('./docs/pages/reference').then((m) => ({ Component: m.ReferenceEntry }))),
      page('natives', () => import('./docs/pages/natives').then((m) => ({ Component: m.NativesPage }))),
      page('natives/:name', () => import('./docs/pages/natives').then((m) => ({ Component: m.NativePage }))),
      page('catalog', () => import('./docs/pages/catalog').then((m) => ({ Component: m.CatalogHome }))),
      page('catalog/objects', () => import('./docs/pages/catalog').then((m) => ({ Component: m.ObjectsPage }))),
      page('catalog/:kind', () => import('./docs/pages/catalog').then((m) => ({ Component: m.CatalogKindPage }))),
      page('catalog/:kind/:name', () => import('./docs/pages/catalog').then((m) => ({ Component: m.CatalogEntryPage }))),
      page('*', () => import('./docs/pages/guide').then((m) => ({ Component: m.GuidePage }))),
    ],
  },
  {
    element: <AuthLayout />,
    children: [
      page('/login', () => import('./pages/login').then((m) => ({ Component: m.LoginPage }))),
      page('/register', () => import('./pages/register').then((m) => ({ Component: m.RegisterPage }))),
      page('/forgot-password', () => import('./pages/password').then((m) => ({ Component: m.ForgotPasswordPage }))),
      page('/reset-password', () => import('./pages/password').then((m) => ({ Component: m.ResetPasswordPage }))),
      page('/verify-email', () => import('./pages/verify-email').then((m) => ({ Component: m.VerifyEmailPage }))),
      page('/oauth/authorize', () => import('./pages/oauth-authorize').then((m) => ({ Component: m.OAuthAuthorizePage }))),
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
      page('/browse/:id', () => import('./pages/server-page').then((m) => ({ Component: m.ServerPublicPage }))),
      page('/downloads', () => import('./pages/downloads').then((m) => ({ Component: m.DownloadsPage }))),
      page('/subscription', () => import('./pages/subscription').then((m) => ({ Component: m.SubscriptionPage }))),
      page('/support', () => import('./pages/support').then((m) => ({ Component: m.SupportPage }))),
      page('/support/:id', () => import('./pages/ticket').then((m) => ({ Component: m.TicketPage }))),
      page('/profile', () => import('./pages/account').then((m) => ({ Component: m.ProfileSettingsPage }))),
      page('/u/:key', () => import('./pages/profile').then((m) => ({ Component: m.ProfilePage }))),
      page('/account', () => import('./pages/account').then((m) => ({ Component: m.AccountPage }))),
      page('/staff/tickets', () => import('./pages/staff-tickets').then((m) => ({ Component: m.StaffTicketsPage }))),
      page('/staff/reports', () => import('./pages/staff-reports').then((m) => ({ Component: m.StaffReportsPage }))),
      page('/admin/users', () => import('./pages/admin-users').then((m) => ({ Component: m.AdminUsersPage }))),
      page('*', () => import('./pages/not-found').then((m) => ({ Component: m.NotFoundPage }))),
    ],
  },
]);
