import {
  SelfHostingPage,
  selfHostingMetadata,
} from "@/components/docs/self-hosting-page"

export const generateMetadata = () => selfHostingMetadata("reference")

export default function Page() {
  return <SelfHostingPage page="reference" />
}
