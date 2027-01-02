import { createFileRoute } from '@tanstack/react-router'
import { AddressOf } from '../components/address/page'

// An app's address on the internet. A home that one computer keeps has it beside its first page.

export const Route = createFileRoute('/address/$app')({
  component: () => <AddressOf app={Route.useParams().app} />,
})
