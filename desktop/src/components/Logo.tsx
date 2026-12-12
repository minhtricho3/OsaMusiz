import React from "react";
import logoIcon from "@brand/logo.png";
import logoWithText from "@brand/logowithtext.png";

interface LogoProps {
  collapsed?: boolean;
  className?: string;
  variant?: "sidebar" | "about" | "splash";
}

/**
 * Shared OsaMusiz brand logo component.
 * Uses the original project assets `logo.png` and `logowithtext.png` without modification.
 */
export const Logo: React.FC<LogoProps> = ({
  collapsed = false,
  className = "",
  variant = "sidebar",
}) => {
  if (variant === "about" || variant === "splash") {
    return (
      <div className={`flex items-center justify-center ${className}`}>
        <img
          src={logoWithText}
          alt="OsaMusiz"
          draggable={false}
          className="h-14 w-auto max-w-full object-contain select-none mix-blend-lighten"
        />
      </div>
    );
  }

  return (
    <div
      className={`relative flex items-center overflow-hidden transition-all duration-200 ${
        collapsed ? "justify-center w-10 h-10 mx-auto" : "justify-start h-10 w-full px-1"
      } ${className}`}
    >
      {collapsed ? (
        <img
          src={logoIcon}
          alt="OsaMusiz"
          draggable={false}
          className="w-9 h-9 object-contain rounded-lg select-none transition-transform duration-200 hover:scale-105"
        />
      ) : (
        <img
          src={logoWithText}
          alt="OsaMusiz"
          draggable={false}
          className="h-11 w-auto max-w-[178px] object-contain object-left select-none mix-blend-lighten scale-[1.22] origin-left transition-opacity duration-200"
        />
      )}
    </div>
  );
};
