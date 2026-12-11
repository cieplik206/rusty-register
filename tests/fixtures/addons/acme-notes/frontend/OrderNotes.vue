<!--
    Acme Notes on the order screen: the order's internal notes and a form to add one. The server
    sends the props (`NotesProps` in the crate); the form posts with the panel's CSRF token through
    Inertia, and a rejected note shows the server's message under the field.
-->
<script setup lang="ts">
import { useForm } from '@inertiajs/vue3'
import { computed } from 'vue'
import { Button, FormField, TextInput, variants } from '@rusty-register/admin'

type Note = { id: number; text: string }

/** `NotesProps` in the crate. */
type NotesProps = {
    orderId: number
    incrementId: string
    notes: Note[]
    storeUrl: string | null
    maxLength: number
}

// A section component's props (`SectionProps<NotesProps>` in `@rusty-register/admin`), spelled
// out here: Vue's compiler reads `defineProps` types from this file only.
const section = defineProps<{ sectionId: string; mount: string; props: NotesProps }>()

const notes = computed(() => section.props)

const form = useForm({ note: '' })

function submit(): void {
    if (!notes.value.storeUrl) {
        return
    }
    form.post(notes.value.storeUrl, {
        preserveScroll: true,
        onSuccess: () => form.reset('note'),
    })
}
</script>

<template>
    <section :class="variants.CARD_CLASS" :aria-labelledby="`${sectionId}-title`" data-acme-notes>
        <h2 :id="`${sectionId}-title`" :class="variants.CARD_TITLE_CLASS">Acme Notes — order #{{ notes.incrementId }}</h2>

        <ul v-if="notes.notes.length" class="mb-4 grid gap-2" data-acme-notes-list>
            <li v-for="note in notes.notes" :key="note.id" class="rounded-sm bg-surface-muted p-2 text-sm text-fg">{{ note.text }}</li>
        </ul>
        <p v-else class="mb-4 text-sm text-subtle">No notes yet.</p>

        <form v-if="notes.storeUrl" class="grid gap-2.5" novalidate @submit.prevent="submit">
            <FormField label="New note" name="note" :error="form.errors.note" :hint="`Up to ${notes.maxLength} characters.`" required>
                <template #default="{ id, invalid, describedBy }">
                    <TextInput :id="id" v-model="form.note" name="note" :invalid="invalid" :aria-describedby="describedBy" />
                </template>
            </FormField>
            <div>
                <Button type="submit" variant="primary" :loading="form.processing">Add note</Button>
            </div>
        </form>
    </section>
</template>
