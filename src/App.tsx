import React, { useEffect, useMemo, useState } from "react";
import { Routes, Route, Navigate, Outlet } from "react-router-dom";
import { AuthProvider, useAuth } from "./contexts/AuthContext";
import { CurrencyProvider } from "./contexts/CurrencyContext";
import ProtectedRoute from "./components/ProtectedRoute";
import PublicRoute from "./components/PublicRoute";
import LoadingSpinner from "./components/LoadingSpinner";
import { useWebSocket } from "./hooks/useWebSocket";
import ConnectionStatusBanner from "./components/ConnectionStatusBanner";
import { resolveWebSocketUrl } from "./utils/wsUrl";
import { Toaster } from "react-hot-toast";

// Layout — loaded eagerly (always visible)
import Sidebar from "./components/Layout/Sidebar";
import Header from "./components/Layout/Header";

// Error boundaries (#524, #1151)
import { ErrorBoundary, RouteErrorBoundary } from "./components/ErrorBoundary";

import { apiClient } from "./utils/api";

// ── Lazy-loaded route-level views ────────────────────────────────────────────
// Public
const AuthPage = React.lazy(
  () => import("./components/Auth/AuthPage")
);

// User routes
const UserDashboard = React.lazy(
  () => import("./components/Dashboard/UserDashboard")
);
const BalancesView = React.lazy(
  () => import("./components/Balances/BalancesView")
);
const DepositsView = React.lazy(
  () => import("./components/Deposits/DepositsView")
);
const QRCodeGenerator = React.lazy(
  () => import("./components/QRCode/QRCodeGenerator")
);
const WithdrawView = React.lazy(
  () => import("./components/Withdraw/WithdrawView")
);
const SwapView = React.lazy(
  () => import("./components/Swap/SwapView")
);
const BillsView = React.lazy(
  () => import("./components/Bills/BillsView")
);
const SplitPaymentView = React.lazy(
  () => import("./components/Split/SplitPaymentView")
);
const ScheduledPaymentsView = React.lazy(
  () => import("./components/ScheduledPayments/ScheduledPaymentsView")
);
const MultiCurrencyView = React.lazy(
  () => import("./components/MultiCurrency/MultiCurrencyView")
);
const SettingsView = React.lazy(
  () => import("./components/Settings/SettingsView")
);
const KYCForm = React.lazy(
  () => import("./components/KYC/KYCForm")
);
const ApiTest = React.lazy(
  () => import("./components/Test/ApiTest")
);

// Admin routes — their own chunk so non-admin users never load them
const AdminDashboard = React.lazy(
  () => import("./components/Admin/AdminDashboard")
);
const AdminUsers = React.lazy(
  () => import("./components/Admin/AdminUsers")
);
const AdminPayouts = React.lazy(
  () => import("./components/Admin/AdminPayouts")
);
const AdminKyc = React.lazy(
  () => import("./components/Admin/AdminKyc")
);
const AdminDisputes = React.lazy(
  () => import("./components/Admin/AdminDisputes")
);
const AdminTransactions = React.lazy(
  () => import("./components/Admin/AdminTransactions")
);
const AdminHealth = React.lazy(
  () => import("./components/Admin/AdminHealth")
);

// ── Shared suspense fallback ─────────────────────────────────────────────────
function RouteLoader() {
  return (
    <div className="min-h-[60vh] grid place-items-center">
      <LoadingSpinner />
    </div>
  );
}

// ── Route-level error boundary wrapper (#1151) ───────────────────────────────
// Ensures every top-level route component is wrapped in an ErrorBoundary so a
// render failure in one view never white-screens the whole app.
function RouteBoundary({
  name,
  children,
}: {
  name: string;
  children: React.ReactNode;
}) {
  return (
    <RouteErrorBoundary name={name}>
      <Suspense fallback={<RouteLoader />}>{children}</Suspense>
    </RouteErrorBoundary>
  );
}

// ── Private app layout with auth guard ──────────────────────────────────────
const PrivateLayout: React.FC = () => {
  const { user, isLoading } = useAuth();
  const wsUrl = useMemo(() => {
    try {
      return resolveWebSocketUrl(import.meta.env.VITE_WS_URL);
    } catch (error) {
      console.error(
        "[WebSocket] Real-time updates disabled:",
        error instanceof Error ? error.message : error
      );
      return null;
    }
  }, []);
  const { isConnected } = useWebSocket(wsUrl ?? "", wsUrl ? user?.id : undefined);
  const [sidebarOpen, setSidebarOpen] = React.useState(false);
  const isAdmin = user?.role === "admin" || user?.role === "super_admin";

  useEffect(() => {
    if (!user) {
      return;
    }

    const syncBalances = async () => {
      try {
        await apiClient.get("/balances/sync");
        console.log("✅ Balance sync triggered");
      } catch (err) {
        console.error("❌ Balance sync failed:", err);
      }
    };

    syncBalances();
    const intervalId = setInterval(syncBalances, 30000);

    return () => clearInterval(intervalId);
  }, [user]);

  if (isLoading) {
    return (
      <div className="min-h-screen grid place-items-center">
        <div className="text-gray-500">Loading...</div>
      </div>
    );
  }

  if (!user) {
    return <Navigate to="/auth" replace />;
  }

  return (
    <CurrencyProvider>
      <div className="min-h-screen bg-gray-50 flex">
        <Toaster position="top-center" reverseOrder={false} />
        <Sidebar
          isAdmin={isAdmin}
          isOpen={sidebarOpen}
          onClose={() => setSidebarOpen(false)}
        />

        <div className="flex-1 flex flex-col overflow-hidden lg:ml-[280px]">
          <Header isAdmin={isAdmin} onMenuClick={() => setSidebarOpen(true)} />

          <main className="flex-1 overflow-y-auto mt-[80px] z-0">
            <ConnectionStatusBanner connectionState={connectionState} />
            {isConnected && (
              <div className="bg-emerald-50 border-b border-emerald-200 px-4 lg:px-6 py-2">
                <div className="flex items-center space-x-2 text-sm text-emerald-700">
                  <div className="w-2 h-2 bg-emerald-500 rounded-full animate-pulse" />
                  <span>Live updates connected</span>
                </div>
              </div>
            )}
            <div className="p-4 lg:p-6">
              {/*
               * Route-level error boundary (#524):
               * A render failure inside any lazy-loaded view renders a safe
               * fallback for that route only — the sidebar/header remain usable.
               */}
              <RouteErrorBoundary name="main-outlet">
                <Suspense fallback={<RouteLoader />}>
                  <Outlet />
                </Suspense>
              </RouteErrorBoundary>
            </div>
          )}
          <div className="p-4 lg:p-6">
            {/*
             * Route-level error boundary (#524, #1151):
             * A render failure inside any lazy-loaded view renders a safe
             * fallback for that route only — the sidebar/header remain usable.
             */}
            <RouteErrorBoundary name="main-outlet">
              <Suspense fallback={<RouteLoader />}>
                <Outlet />
              </Suspense>
            </RouteErrorBoundary>
          </div>
        </main>
      </div>
      </div>
    </CurrencyProvider>
  );
};

// ── Guard for admin-only sections ────────────────────────────────────────────
const AdminGuard: React.FC = () => {
  const { user, refreshUser } = useAuth();
  const [status, setStatus] = useState<"checking" | "authorized" | "denied">(
    "checking"
  );

  useEffect(() => {
    let cancelled = false;

    const verify = async () => {
      try {
        const freshUser = await refreshUser();
        if (cancelled) return;
        const isAdmin =
          freshUser?.role === "admin" || freshUser?.role === "super_admin";
        setStatus(isAdmin ? "authorized" : "denied");
      } catch {
        // Token invalid/expired or claims fetch failed — treat as revoked.
        if (!cancelled) setStatus("denied");
      }
    };

    verify();
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  if (!user) {
    return <Navigate to="/auth" replace />;
  }

  if (status === "checking") {
    return (
      <div className="flex items-center justify-center min-h-screen">
        <LoadingSpinner />
      </div>
    );
  }

  if (status === "denied") {
    return <Navigate to="/" replace />;
  }

  return <Outlet />;
};

// ── App routes ───────────────────────────────────────────────────────────────
function AppRoutes() {
  return (
    <Routes>
      {/* Public route */}
      <Route
        path="/auth"
        element={
          <PublicRoute>
            {/* Route-level boundary for the auth page (#524, #1151) */}
            <RouteBoundary name="auth">
              <AuthPage />
            </RouteBoundary>
          </PublicRoute>
        }
      />

      {/* Private routes */}
      <Route element={<PrivateLayout />}>
        {/* Default dashboard */}
        <Route
          index
          element={
            <ProtectedRoute>
              <RouteBoundary name="dashboard">
                <UserDashboard />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />

        {/* User routes */}
        <Route
          path="dashboard"
          element={
            <ProtectedRoute>
              <RouteBoundary name="dashboard">
                <UserDashboard />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />
        <Route
          path="balances"
          element={
            <ProtectedRoute>
              <RouteBoundary name="balances">
                <BalancesView />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />
        <Route
          path="deposits"
          element={
            <ProtectedRoute>
              <RouteBoundary name="deposits">
                <DepositsView />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />
        <Route
          path="qr-code"
          element={
            <ProtectedRoute>
              <RouteBoundary name="qr-code">
                <QRCodeGenerator />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />
        <Route
          path="withdraw"
          element={
            <ProtectedRoute>
              <RouteBoundary name="withdraw">
                <WithdrawView />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />
        <Route
          path="swap"
          element={
            <ProtectedRoute>
              <RouteBoundary name="swap">
                <SwapView />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />
        <Route
          path="bills"
          element={
            <ProtectedRoute>
              <RouteBoundary name="bills">
                <BillsView />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />
        <Route
          path="split"
          element={
            <ProtectedRoute>
              <RouteBoundary name="split">
                <SplitPaymentView />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />
        <Route
          path="multi-currency"
          element={
            <ProtectedRoute>
              <RouteBoundary name="multi-currency">
                <MultiCurrencyView />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />
        <Route
          path="scheduled-payments"
          element={
            <ProtectedRoute requireKyc={true}>
              <ScheduledPaymentsView />
            </ProtectedRoute>
          }
        />
        <Route
          path="settings"
          element={
            <ProtectedRoute>
              <RouteBoundary name="settings">
                <SettingsView />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />
        <Route
          path="kyc"
          element={
            <ProtectedRoute>
              <RouteBoundary name="kyc">
                <KYCForm />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />
        <Route
          path="api-test"
          element={
            <ProtectedRoute>
              <RouteBoundary name="api-test">
                <ApiTest />
              </RouteBoundary>
            </ProtectedRoute>
          }
        />

        {/* Admin routes */}
        <Route element={<AdminGuard />}>
          <Route
            path="admin"
            element={
              <RouteBoundary name="admin-dashboard">
                <AdminDashboard />
              </RouteBoundary>
            }
          />
          <Route
            path="admin/users"
            element={
              <RouteBoundary name="admin-users">
                <AdminUsers />
              </RouteBoundary>
            }
          />
          <Route
            path="admin/payouts"
            element={
              <RouteBoundary name="admin-payouts">
                <AdminPayouts />
              </RouteBoundary>
            }
          />
          <Route
            path="admin/kyc"
            element={
              <RouteBoundary name="admin-kyc">
                <AdminKyc />
              </RouteBoundary>
            }
          />
          <Route
            path="admin/disputes"
            element={
              <RouteBoundary name="admin-disputes">
                <AdminDisputes />
              </RouteBoundary>
            }
          />
          <Route
            path="admin/transactions"
            element={
              <RouteBoundary name="admin-transactions">
                <AdminTransactions />
              </RouteBoundary>
            }
          />
          <Route
            path="admin/health"
            element={
              <RouteBoundary name="admin-health">
                <AdminHealth />
              </RouteBoundary>
            }
          />
        </Route>
      </Route>

      {/* Fallback */}
      <Route path="*" element={<Navigate to="/" replace />} />
    </Routes>
  );
}

// ── Root app ─────────────────────────────────────────────────────────────────
function App() {
  return (
    <ErrorBoundary name="app-root">
      <AuthProvider>
        <AppRoutes />
      </AuthProvider>
    </ErrorBoundary>
  );
}

export default App;
