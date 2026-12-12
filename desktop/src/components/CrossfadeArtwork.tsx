import React, { useEffect, useState } from "react";
import { Music2 } from "lucide-react";
import { resolveArtworkSrc } from "@/services/api";

interface CrossfadeArtworkProps {
  artworkPath?: string | null;
  artworkUrl?: string | null;
  alt: string;
  className?: string;
  iconSize?: number;
}

/**
 * Smooth crossfading album cover inspired by desktop-main's CrossfadeCover.
 * Keeps the previous cover visible until the incoming cover loads, then crossfades smoothly.
 */
export const CrossfadeArtwork: React.FC<CrossfadeArtworkProps> = ({
  artworkPath,
  artworkUrl,
  alt,
  className = "w-12 h-12 rounded-xl",
  iconSize = 18,
}) => {
  const nextSrc = resolveArtworkSrc(artworkPath, artworkUrl);
  const [currentSrc, setCurrentSrc] = useState<string | null>(nextSrc);
  const [incomingSrc, setIncomingSrc] = useState<string | null>(null);
  const [incomingReady, setIncomingReady] = useState(false);

  useEffect(() => {
    if (nextSrc === currentSrc) return;
    if (!nextSrc) {
      setCurrentSrc(null);
      setIncomingSrc(null);
      setIncomingReady(false);
      return;
    }
    setIncomingSrc(nextSrc);
    setIncomingReady(false);
  }, [nextSrc, currentSrc]);

  if (!currentSrc && !incomingSrc) {
    return (
      <div
        className={`flex items-center justify-center bg-[#161616] border border-white/[0.06] text-white/25 shrink-0 ${className}`}
      >
        <Music2 size={iconSize} />
      </div>
    );
  }

  return (
    <div className={`relative overflow-hidden bg-[#161616] shrink-0 ${className}`}>
      {currentSrc && (
        <img
          src={currentSrc}
          alt={alt}
          decoding="async"
          className="absolute inset-0 w-full h-full object-cover"
        />
      )}
      {incomingSrc && (
        <img
          src={incomingSrc}
          alt={alt}
          decoding="async"
          onLoad={() => {
            setIncomingReady(true);
            window.setTimeout(() => {
              setCurrentSrc(incomingSrc);
              setIncomingSrc(null);
              setIncomingReady(false);
            }, 260);
          }}
          onError={() => {
            setIncomingSrc(null);
            setIncomingReady(false);
          }}
          className={`absolute inset-0 w-full h-full object-cover transition-opacity duration-250 ease-out ${
            incomingReady ? "opacity-100" : "opacity-0"
          }`}
        />
      )}
    </div>
  );
};
