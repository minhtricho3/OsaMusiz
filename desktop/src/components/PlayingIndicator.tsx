import React from "react";

export const PlayingIndicator: React.FC<{ playing?: boolean }> = ({ playing = true }) => (
  <div className="flex items-end gap-[2px] h-3.5 w-3.5 shrink-0" aria-hidden="true">
    {[0, 1, 2].map((i) => (
      <span
        key={i}
        className={`w-[3px] rounded-full bg-[#D8F5C4] ${
          playing ? "osa-eq-bar" : "h-1 opacity-50"
        }`}
        style={
          playing
            ? {
                height: "100%",
                animationDelay: `${i * 180}ms`,
                animationDuration: `${680 + i * 110}ms`,
              }
            : undefined
        }
      />
    ))}
  </div>
);
