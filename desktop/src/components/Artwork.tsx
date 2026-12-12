import React, { useState } from "react";
import { Music2 } from "lucide-react";
import { resolveArtworkSrc } from "@/services/api";

interface ArtworkProps {
  artworkPath?: string | null;
  artworkUrl?: string | null;
  alt: string;
  className?: string;
  iconSize?: number;
}

export const Artwork: React.FC<ArtworkProps> = React.memo(
  ({ artworkPath, artworkUrl, alt, className = "w-12 h-12 rounded-lg", iconSize = 18 }) => {
    const [failed, setFailed] = useState(false);
    const src = resolveArtworkSrc(artworkPath, artworkUrl);

    if (!src || failed) {
      return (
        <div
          className={`flex items-center justify-center bg-[#161616] border border-white/[0.06] text-white/25 shrink-0 ${className}`}
        >
          <Music2 size={iconSize} />
        </div>
      );
    }

    return (
      <img
        src={src}
        alt={alt}
        loading="lazy"
        decoding="async"
        onError={() => setFailed(true)}
        className={`object-cover bg-[#161616] shrink-0 ${className}`}
      />
    );
  }
);

Artwork.displayName = "Artwork";
