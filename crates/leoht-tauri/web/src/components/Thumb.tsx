// One photo's picture: the thumbnail from the leoht:// protocol, a quiet placeholder while it
// loads, or the words saying why it cannot be shown (never a blank tile, FR-BRW-10).

import { memo, useState } from "react";

export interface ThumbProps {
  url: string | null;
  size: number;
  placeholder: string | null;
  onLoad?: () => void;
}

export const Thumb = memo(function Thumb({ url, size, placeholder, onLoad }: ThumbProps) {
  const [failedUrl, setFailedUrl] = useState<string | null>(null);
  const failed = url !== null && failedUrl === url;
  const style = { width: size, height: size };
  if (placeholder !== null || failed) {
    return (
      <div className="thumb thumb-placeholder" style={style}>
        <span>{placeholder ?? "Can't show this photo"}</span>
      </div>
    );
  }
  return (
    <div className="thumb" style={style}>
      {url && (
        <img
          key={url}
          src={url}
          alt=""
          decoding="async"
          draggable={false}
          onLoad={onLoad}
          onError={() => setFailedUrl(url)}
        />
      )}
    </div>
  );
});
