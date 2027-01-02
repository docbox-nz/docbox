use crate::{ProcessingConfig, QueuedUpload, html_to_text::html_to_text};
use base64::{Engine, prelude::BASE64_STANDARD};
use bytes::Bytes;
use docbox_database::models::generated_file::GeneratedFileType;
use docbox_search::models::DocumentPage;
use mail_parser::{
    Address, AddressList, Mailbox, MessageParser, decoders::html::html_to_text as mail_html_to_text,
};
use mime::Mime;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{AdditionalProcessingFile, ProcessingError, ProcessingIndexMetadata, ProcessingOutput};

/// Sane maximum for attachments count (Really big thread with lots of images)
const MAX_EMAIL_ATTACHMENTS: usize = 1_000;

#[derive(Debug, Error)]
pub enum EmailProcessingError {
    /// Email is missing at least one From: header
    #[error("email must have at least one sender")]
    MissingSender,

    /// JSON serialization failure for metadata storage
    #[error("failed to serialize email metadata: {0}")]
    MetadataSerialize(serde_json::Error),

    #[error("email contains more than the maximum allowed attachments")]
    TooManyAttachments,
}

/// Checks if the provided mime is for an email
pub fn is_mail_mime(mime: &Mime) -> bool {
    mime.essence_str() == "message/rfc822"
}

/// JSON document version of the email metadata, extracts
#[derive(Debug, Serialize, Deserialize)]
pub struct EmailMetadataDocument {
    /// Source of the email
    pub from: EmailEntity,
    /// Destination of the email
    pub to: Vec<EmailEntity>,
    /// cc'ed emails
    pub cc: Vec<EmailEntity>,
    /// bcc'ed emails
    pub bcc: Vec<EmailEntity>,
    /// Email subject line
    pub subject: Option<String>,
    /// Send date of the email (rfc3339)
    pub date: Option<String>,
    /// Optional message ID
    pub message_id: Option<String>,
    /// Collection of headers
    pub headers: Vec<EmailHeader>,
    /// List of attachments
    pub attachments: Vec<EmailAttachment>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailAttachment {
    /// Name of the attachment
    pub name: String,
    pub length: usize,
    pub mime: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailHeader {
    pub name: String,
    pub value: String,
}

/// Optional address and name combination, usually at least one part
/// of this exists, this is used for headers like To, From, ..etc
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EmailEntity {
    pub name: Option<String>,
    pub address: Option<String>,
}

impl From<Mailbox<'_>> for EmailEntity {
    fn from(value: Mailbox<'_>) -> Self {
        EmailEntity {
            address: value.address().map(|value| value.to_string()),
            name: value.name().map(|value| value.to_string()),
        }
    }
}

/// Turns a [Address] into a collection of email entities
fn map_email_address(address: Option<AddressList<'_>>) -> Vec<EmailEntity> {
    let mut entities = Vec::new();
    let address = match address {
        Some(value) => value,
        None => return entities,
    };

    for address in address.iter() {
        match address {
            Address::Mailbox(value) => {
                entities.push(EmailEntity::from(value));
            }
            Address::Group(group) => {
                entities.extend(group.mailboxes().map(EmailEntity::from));
            }
        }
    }

    entities
}

pub fn process_email(
    config: &Option<ProcessingConfig>,
    file_bytes: &[u8],
) -> Result<ProcessingOutput, ProcessingError> {
    let is_allowed_attachments = config
        .as_ref()
        // Config is nothing or
        .is_none_or(|config| {
            // Email config is nothing or
            config
                .email
                .as_ref()
                // Skip attachments is specified and true
                .is_none_or(|email| email.skip_attachments.is_none_or(|value| !value))
        });

    let parser = MessageParser::default();
    let message = match parser.parse(file_bytes) {
        Some(value) => value,
        None => {
            // Nothing could be extracted from the file
            return Ok(ProcessingOutput::default());
        }
    };

    let from = map_email_address(message.from());

    let from = from
        .first()
        // Email must have at least one sender
        .ok_or(EmailProcessingError::MissingSender)?
        .clone();

    let to = map_email_address(message.to());
    let cc = map_email_address(message.cc());
    let bcc = map_email_address(message.bcc());

    let subject = message.subject().map(|value| value.to_string());
    let date = message
        .date()
        // Turn the date into an ISO date
        .map(|value| value.to_rfc3339());
    let message_id = message.message_id().map(|value| value.to_string());

    let headers: Vec<_> = message
        .headers()
        .iter()
        .map(|header| EmailHeader {
            name: header.raw_name().to_string(),
            value: String::from_utf8_lossy(header.raw_value()).to_string(),
        })
        .collect();

    let mut attachments: Vec<EmailAttachment> = Vec::new();
    let mut additional_files: Vec<AdditionalProcessingFile> = Vec::new();

    let text_body = message
        .root()
        .text_body()
        .find(|part| part.in_text_body())
        .and_then(|body| body.text())
        .map(|body| body.to_string());

    // Get the HTML body
    let mut html_body = message
        .root()
        .html_body()
        .find(|part| part.in_html_body())
        .and_then(|body| body.html_utf8())
        .map(|body| body.to_string());

    let text_content = match (text_body.as_ref(), html_body.as_ref()) {
        // Clean the text content removing any HTML
        (Some(value), _) => {
            Some(
                html_to_text(value)
                    // Fallback to the email html_to_text on failure (it is infallible)
                    .unwrap_or_else(|_| mail_html_to_text(value).to_string()),
            )
        }
        // Attempt extracting text content from the HTMl
        (_, Some(value)) => {
            Some(
                html_to_text(value)
                    // Fallback to the email html_to_text on failure (it is infallible)
                    .unwrap_or_else(|_| mail_html_to_text(value).to_string()),
            )
        }
        _ => None,
    };

    let attachment_parts = message
        .root()
        .parts()
        .filter(|part| part.is_attachment() || part.is_inline());

    for (index, attachment) in attachment_parts.enumerate() {
        if index >= MAX_EMAIL_ATTACHMENTS {
            return Err(EmailProcessingError::TooManyAttachments.into());
        }
        let name = match attachment.attachment_name().map(|value| value.to_string()) {
            Some(value) => value,
            None => {
                tracing::warn!("ignoring attachment without name");
                continue;
            }
        };

        let length = attachment.decoded_len();
        let raw_mime: String = match attachment.content_type().map(|value| {
            let c_type = value.ctype();
            match value.subtype() {
                Some(subtype) => format!("{}/{}", c_type, subtype),
                None => c_type.to_string(),
            }
        }) {
            Some(value) => value,
            None => {
                tracing::warn!(?name, ?length, "ignoring attachment without mime type");
                continue;
            }
        };

        let mime: Mime = match raw_mime.parse() {
            Ok(value) => value,
            Err(error) => {
                tracing::error!(?error, ?raw_mime, "invalid email attachment file mime type");
                continue;
            }
        };

        let is_inline = attachment
            .content_disposition()
            .is_some_and(|value| value.is_inline());

        // For inline attachments with a content_id we inline them as base64 strings
        // directly into the email content
        if let (true, Some(content_id), Some(html_body)) =
            (is_inline, attachment.content_id(), html_body.as_mut())
        {
            // Create a data URL for the content
            let data = attachment.decoded();
            let base64_data = BASE64_STANDARD.encode(data);
            let data_uri = format!("data:{raw_mime};base64,{base64_data}");

            let key = format!("cid:{content_id}");

            // Replace usages of the CID with the inline variant
            let new_body = html_body.replace(&key, &data_uri);
            *html_body = new_body;
            continue;
        }

        attachments.push(EmailAttachment {
            name: name.clone(),
            length,
            mime: raw_mime,
        });

        // Capture attachments if allowed
        if is_allowed_attachments {
            let bytes = attachment.decoded();
            let bytes = Bytes::copy_from_slice(&bytes);
            additional_files.push(AdditionalProcessingFile {
                fixed_id: None,
                name,
                mime,
                bytes,
            });
        }
    }

    let document = EmailMetadataDocument {
        from,
        to,
        cc,
        bcc,
        subject,
        date,
        message_id,
        headers,
        attachments,
    };

    let metadata_bytes = match serde_json::to_vec(&document) {
        Ok(value) => value,
        Err(error) => {
            tracing::error!(?error, "failed to serialize email json metadata document");
            return Err(ProcessingError::Email(
                EmailProcessingError::MetadataSerialize(error),
            ));
        }
    };

    let pages = text_content.as_ref().map(|value| {
        vec![DocumentPage {
            content: value.to_string(),
            page: 0,
        }]
    });

    let index_metadata = ProcessingIndexMetadata { pages };
    let mut upload_queue = vec![QueuedUpload::new(
        mime::APPLICATION_JSON,
        GeneratedFileType::Metadata,
        metadata_bytes.into(),
    )];

    if let Some(html_body) = html_body {
        upload_queue.push(QueuedUpload::new(
            mime::TEXT_HTML,
            GeneratedFileType::HtmlContent,
            html_body.into_bytes().into(),
        ));
    }

    if let Some(text_body) = text_content {
        upload_queue.push(QueuedUpload::new(
            mime::TEXT_PLAIN,
            GeneratedFileType::TextContent,
            text_body.into_bytes().into(),
        ));
    }

    Ok(ProcessingOutput {
        encrypted: false,
        additional_files,
        index_metadata: Some(index_metadata),
        upload_queue,
    })
}
