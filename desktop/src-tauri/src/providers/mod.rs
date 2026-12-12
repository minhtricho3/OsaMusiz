pub mod local;
pub mod lyrics;
pub mod soundcloud;
pub mod youtube;

use crate::models::{Album, Artist, PaginatedTracks, PlaybackSource, Playlist, Track};
use std::future::Future;
use std::pin::Pin;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

/// Extensible MusicProvider interface decoupling UI from any specific music source.
pub trait MusicProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn search_tracks<'a>(
        &'a self,
        query: &'a str,
        limit: usize,
        next_href: Option<&'a str>,
    ) -> BoxFuture<'a, PaginatedTracks>;
    fn search_artists<'a>(&'a self, query: &'a str, limit: usize) -> BoxFuture<'a, Vec<Artist>>;
    fn search_albums<'a>(&'a self, query: &'a str, limit: usize) -> BoxFuture<'a, Vec<Album>>;
    fn search_playlists<'a>(&'a self, query: &'a str, limit: usize) -> BoxFuture<'a, Vec<Playlist>>;
    fn get_track<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Option<Track>>;
    fn get_artist<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Option<Artist>>;
    fn get_album<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Option<Album>>;
    fn get_playback_source<'a>(&'a self, track: &'a Track) -> BoxFuture<'a, PlaybackSource>;
}
