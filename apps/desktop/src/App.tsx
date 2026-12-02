import React, { useEffect, useState } from "react";
import { AppLauncher } from "./launcher/AppLauncher";
import { Dashboard } from "./dashboard/Dashboard";

export const App: React.FC = () => {
  const [currentScreen, setCurrentScreen] = useState<"launcher" | "dashboard">(
    "launcher"
  );
  const [selectedAppId, setSelectedAppId] = useState<string>("kht2");
  const [theme, setTheme] = useState<"light" | "dark">("light");

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
  }, [theme]);

  // Support hash actions and custom test events
  useEffect(() => {
    const handleAction = (type: string) => {
      if (type === "launcher") {
        setCurrentScreen("launcher");
      } else if (type === "dashboard-kht2") {
        setSelectedAppId("kht2");
        setCurrentScreen("dashboard");
      } else if (type === "dashboard-vhtk2") {
        setSelectedAppId("vhtk2");
        setCurrentScreen("dashboard");
      } else if (type === "control-light") {
        setTheme("light");
        setCurrentScreen("dashboard");
      } else if (type === "control-dark") {
        setTheme("dark");
        setCurrentScreen("dashboard");
      }
    };

    const onCustom = (e: any) => {
      if (e.detail?.type) handleAction(e.detail.type);
    };

    const onHash = () => {
      const hash = window.location.hash.replace(/^#/, "");
      if (hash) handleAction(hash);
    };

    window.addEventListener("atfarm-test-action", onCustom);
    window.addEventListener("hashchange", onHash);
    onHash();

    return () => {
      window.removeEventListener("atfarm-test-action", onCustom);
      window.removeEventListener("hashchange", onHash);
    };
  }, []);

  const toggleTheme = () => {
    setTheme((prev) => (prev === "light" ? "dark" : "light"));
  };

  return (
    <div className="atf-root-wrapper" data-theme={theme}>
      {currentScreen === "launcher" ? (
        <AppLauncher
          onSelectApp={(appId) => {
            setSelectedAppId(appId);
            setCurrentScreen("dashboard");
          }}
          currentTheme={theme}
          onToggleTheme={toggleTheme}
        />
      ) : (
        <Dashboard
          appId={selectedAppId}
          onBackToLauncher={() => setCurrentScreen("launcher")}
          currentTheme={theme}
          onToggleTheme={toggleTheme}
        />
      )}
    </div>
  );
};
