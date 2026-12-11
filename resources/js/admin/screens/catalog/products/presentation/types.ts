export interface FamilyMember {
    product_id: number
    sku: string
    labels: Record<string, string>
}

export interface Family {
    id: number
    labels: Record<string, string>
    members: FamilyMember[]
}

export interface SizeTable {
    headers: string[]
    rows: string[][]
}
