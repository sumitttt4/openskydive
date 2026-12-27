import { PageHero } from "./PageHero";

export default function NotFound() {
  return <>
    <PageHero title="Page not found" label="OpenSkydive home" href="/" />
    <div className="inner">
      <p className="lead">This link may have moved. Find setup instructions in the docs or check the available builds.</p>
      <div className="links">
        <a className="primary" href="/docs">Open docs</a>
        <a href="/download">Downloads →</a>
      </div>
    </div>
  </>;
}
