import { Parachute } from "../components/Parachute";

type Props = {
  title: string;
  label: string;
  href?: string;
};

export function PageHero({ title, label, href }: Props) {
  return (
    <div className="pageHero">
      <div>
        <small><i aria-hidden="true" />{href ? <a href={href}>← {label}</a> : label}</small>
        <h1 id="page-title">{title}</h1>
      </div>
      <Parachute />
    </div>
  );
}
