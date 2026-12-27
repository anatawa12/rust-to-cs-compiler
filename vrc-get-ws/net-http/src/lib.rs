//! vrc-get-vpm's `HttpClient` on `System.Net.Http.HttpClient`, as vrc-get's
//! `impl HttpClient for reqwest::Client` (vrc-get-vpm/src/traits.rs) does with reqwest.
//!
//! The client is given by the caller, which configures the User-Agent, the proxy and the timeouts
//! like vrc-get does with `reqwest::Client::builder()` (`NetHttp.CreateDefaultClient` in
//! dotnet/r2CsNative/NetHttp.cs). The functions with `r2cs_cs` call .NET, and do not run in Rust.
#![cfg_attr(r2cs, r2cs_name_override = "crt_NetHttp")]

use futures::io::AsyncRead;
use indexmap::IndexMap;
use std::io;
use url::Url;
use vrc_get_vpm::HttpClient;

/// A `System.Net.Http.HttpClient`
#[cfg_attr(r2cs, r2cs_cs_type = "System.Net.Http.HttpClient")]
pub struct NetHttpClient {
    _private: (),
}

#[cfg_attr(r2cs, r2cs_cs_type = "System.Net.Http.HttpRequestMessage")]
struct Request {
    _private: (),
}

#[cfg_attr(r2cs, r2cs_cs_type = "System.Net.Http.HttpResponseMessage")]
struct Response {
    _private: (),
}

impl Request {
    #[cfg_attr(
        r2cs,
        r2cs_cs = "new System.Net.Http.HttpRequestMessage(System.Net.Http.HttpMethod.Get, {url})"
    )]
    fn get(url: &Url) -> Request {
        let _ = url;
        unimplemented!()
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "{self}.Headers.TryAddWithoutValidation({name}.ToString(), {value}.ToString())"
    )]
    fn try_add_header(&mut self, name: &str, value: &str) -> bool {
        let _ = (name, value);
        unimplemented!()
    }

    /// reqwest takes any header; HttpClient refuses some on the request (content headers etc.)
    fn header(&mut self, name: &str, value: &str) -> io::Result<()> {
        if self.try_add_header(name, value) {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid header: {name}"),
            ))
        }
    }
}

impl Response {
    #[cfg_attr(r2cs, r2cs_cs = "(ushort){self}.StatusCode")]
    fn status(&self) -> u16 {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.Helpers.Str({self}.ReasonPhrase ?? \"\")")]
    fn reason_phrase(&self) -> &str {
        unimplemented!()
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "{self}.Headers.TryGetValues({name}.ToString(), out var values) && System.Linq.Enumerable.Any(values)"
    )]
    fn has_header(&self, name: &str) -> bool {
        let _ = name;
        unimplemented!()
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "r2CsRuntime.Helpers.Str(System.Linq.Enumerable.First({self}.Headers.GetValues({name}.ToString())))"
    )]
    fn first_header(&self, name: &str) -> &str {
        let _ = name;
        unimplemented!()
    }

    /// The value of the header as it is: HttpClient parses ETag only in its quoted form, and
    /// reqwest returns the raw value
    fn header(&self, name: &str) -> Option<&str> {
        if self.has_header(name) {
            Some(self.first_header(name))
        } else {
            None
        }
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}.Dispose()")]
    fn dispose(self) {}

    /// The body as `AsyncRead` (in C#, `NetworkBody`). The transpiled code disposes it where Rust
    /// drops it (`AsyncRead` is always `r2cs_disposable`), which disposes the response and releases
    /// the connection
    #[cfg_attr(r2cs, r2cs_impl_cs_type = "r2CsRuntime.NetworkBody")]
    #[cfg_attr(
        r2cs,
        r2cs_cs = "IoTasks.Catch(ct => NetHttp.ReadBodyAsync({self}, ct))"
    )]
    async fn into_body(self) -> io::Result<impl AsyncRead + Send> {
        Ok(futures::io::empty())
    }

    /// `reqwest::Response::error_for_status`: 4xx and 5xx are errors (`err_mapped` makes them
    /// `NotFound`)
    fn error_for_status(self, url: &Url) -> io::Result<Response> {
        let status = self.status();
        if !(400..600).contains(&status) {
            return Ok(self);
        }
        let kind = if status < 500 { "client" } else { "server" };
        let message = format!(
            "HTTP status {kind} error ({status} {}) for url ({url})",
            self.reason_phrase()
        );
        self.dispose();
        Err(io::Error::new(io::ErrorKind::NotFound, message))
    }
}

impl NetHttpClient {
    /// The response once its headers are read. The errors of sending are `IOException`
    /// (`NetHttp.SendAsync`)
    #[cfg_attr(
        r2cs,
        r2cs_cs = "IoTasks.Catch(ct => NetHttp.SendAsync({self}, {request}, ct))"
    )]
    async fn send_raw(&self, request: Request) -> io::Result<Response> {
        let _ = request;
        unimplemented!()
    }

    /// like `err_mapped` (vrc-get-vpm/src/utils/mod.rs): reqwest errors are `NotFound` unless
    /// caused by `io::Error`
    async fn send(&self, request: Request, url: &Url) -> io::Result<Response> {
        let response = self.send_raw(request).await.map_err(|e| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("error sending request for url ({url}) ({e})"),
            )
        })?;
        response.error_for_status(url)
    }
}

impl HttpClient for NetHttpClient {
    #[cfg_attr(r2cs, r2cs_impl_cs_type = "r2CsRuntime.NetworkBody")]
    async fn get(
        &self,
        url: &Url,
        headers: &IndexMap<&str, &str>,
    ) -> io::Result<impl AsyncRead + Send> {
        let mut request = Request::get(url);
        for (&name, &value) in headers {
            request.header(name, value)?;
        }
        let response = self.send(request, url).await?;
        response.into_body().await
    }

    #[cfg_attr(r2cs, r2cs_impl_cs_type = "r2CsRuntime.NetworkBody")]
    async fn get_with_etag(
        &self,
        url: &Url,
        headers: &IndexMap<Box<str>, Box<str>>,
        current_etag: Option<&str>,
    ) -> io::Result<Option<(impl AsyncRead + Send, Option<Box<str>>)>> {
        let mut request = Request::get(url);
        for (name, value) in headers {
            request.header(name, value)?;
        }
        if let Some(etag) = current_etag {
            request.header("If-None-Match", etag)?;
        }
        let response = self.send(request, url).await?;

        if current_etag.is_some() && response.status() == 304 {
            // for requests with etag, 304 means cache matched
            response.dispose();
            return Ok(None);
        }

        let etag = response.header("ETag").map(Into::into);
        let body = response.into_body().await?;
        Ok(Some((body, etag)))
    }
}
