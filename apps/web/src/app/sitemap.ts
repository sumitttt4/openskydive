import {origin,routes} from "./content";
export const dynamic="force-static";
export default function sitemap(){return ["",...routes].map(r=>({url:origin+"/"+r}))}
